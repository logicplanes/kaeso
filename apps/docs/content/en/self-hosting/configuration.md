---
title: Configuration
description: Every setting of a Kaeso install, where it goes and how the gateway reads it.
order: 6
---

An install keeps its settings next to `compose.yaml`. The variables in [the first table](#settings-in-env) go in `.env`; every other gateway setting goes in `compose.override.yaml`:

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
| `KAESO_SMTP_HOST`, `KAESO_SMTP_PORT`, `KAESO_SMTP_TLS`, `KAESO_SMTP_USER`, `KAESO_SMTP_PASSWORD`, `KAESO_SMTP_FROM` | `KAESO_SMTP_HOST`, unless emails are only logged | How the gateway sends email ([email](#email)). |
| `KAESO_MAIL_TRANSPORT` | no | `log` to only log emails instead of sending them. |
| `KAESO_UPDATER_TOKEN`, `COMPOSE_PROFILES` | no | The token the gateway and the updater share, and `updater` to start the updater ([the updater](upgrades.md#the-updater)). |
| `KAESO_DIR` | with the updater | The install's folder, the only folder the updater's Docker proxy allows bind mounts from. |
| `DOCKER_SOCKET` | no | The path of Docker's socket for the updater, when it isn't `/var/run/docker.sock`. |
| `KAESO_SEARCH_ENGINES` | no | `true` to let search engines and AI crawlers index the sign-in page; `false`, the default, keeps the whole install out of them. Compose passes it to the gateway and the console ([search engines](#search-engines)). |
| `KAESO_TRUSTED_PROXIES` | no | The networks of proxies whose `X-Forwarded-For` the gateway believes, `127.0.0.0/8,::1/128` and `EDGE_SUBNET` by default. Set it to your own proxy's address ([your own reverse proxy](domains-and-tls.md#use-your-own-reverse-proxy)). |
| `EDGE_SUBNET` | no | The subnet of the `edge` network, `172.30.83.0/24` by default, whose `X-Forwarded-For` the gateway believes. Change it when the server already uses that range. |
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

Memory takes Docker's units, such as `768m` or `3g`. Docker stops and restarts a service that reaches its memory limit. ClickHouse sizes its own memory use to the limit. PostgreSQL gives a quarter of its limit to shared buffers and plans with three quarters as cache.

Valkey keeps its data within `VALKEY_MAXMEMORY`, `512mb` by default, which stays below `VALKEY_MEMORY` so Valkey is never stopped for memory. It never evicts a key to make room, so a rate or budget counter is never dropped without notice.

When Valkey is full, it refuses new keys. Until there is room again, the gateway serves from PostgreSQL instead of its cache. It lets requests under rate limits and soft budgets through, and answers `503` under hard budgets. Most of Valkey's memory holds [reasoning continuity](#reasoning-continuity), which `continuity.reasoning_ttl` bounds.

Docker rotates each service's log at 10 MB and keeps five files.

## How the gateway reads settings

- **Environment variables.** Each setting has one, such as `KAESO_LOG_LEVEL`. An empty variable counts as unset.
- **A TOML file.** `KAESO_CONFIG=/etc/kaeso/kaeso.toml` reads settings from a file, with the TOML keys below; an empty `KAESO_CONFIG` reads none. An environment variable wins over the file, and a key that isn't a setting is an error. [`kaeso.example.toml`](https://github.com/logicplanes/kaeso/releases/latest/download/kaeso.example.toml) sets every setting but the secrets.
- **Secrets from files.** Every secret can instead come from the file named in `<VARIABLE>_FILE`, such as `KAESO_MASTER_KEYS_FILE=/run/secrets/master_keys`. A trailing newline is ignored, and setting both is an error.
- **Checked at startup.** The gateway doesn't start when a setting is missing or invalid. Its message names the setting and never prints a secret. `kaeso-gateway config check` runs the same checks without starting it ([the gateway keeps restarting](troubleshooting.md#the-gateway-keeps-restarting)). A `KAESO_` variable that names no setting is ignored, with a warning in the log.

| Type | Values |
| --- | --- |
| text | Text, URLs, addresses (`0.0.0.0:8080`), durations of whole numbers with units (`250ms`, `10s`, `5m`, `24h`, `2d`, or `1h 30m` combined), sizes (`32MiB`, `1MB`, or a number of bytes) and the listed choices |
| bool | `true` or `false`; also `1` and `0`, `yes` and `no`, `on` and `off` |
| integer | A whole number, zero or more |

## Settings

### Listening

| Variable<br>TOML key | Type | Default | What it does |
| --- | --- | --- | --- |
| `KAESO_LISTEN`<br>`listen` | text | `0.0.0.0:8080` | Address of the model API, the Platform API and the health checks. |
| `KAESO_METRICS_LISTEN`<br>`metrics_listen` | text | `127.0.0.1:9100` | Address of the Prometheus metrics. Never route it publicly. The gateway image sets `0.0.0.0:9100`, so a port published from the container reaches it; [health and metrics](monitoring.md#metrics) shows how. |
| `KAESO_PUBLIC_URL`<br>`public_url` | text | required | The address people and apps use, such as `https://kaeso.example.com`, without a path. It must be `https`, except `http` on a loopback address for development. |
| `KAESO_TRUSTED_PROXIES`<br>`trusted_proxies` | text | `127.0.0.0/8,::1/128` | Comma-separated networks of proxies whose `X-Forwarded-For` the gateway believes. `trusted_proxies = ""` in the TOML file trusts none; an empty variable keeps the default. |
| `KAESO_SHUTDOWN_GRACE`<br>`shutdown_grace` | text | `30s` | How long requests and streams in flight may run after a shutdown signal. Those still open then end with 503 and are charged and logged. Compose gives the gateway 75 seconds to stop; when you raise this, raise the `gateway` service's `stop_grace_period` in `compose.override.yaml` by as much. |
| `KAESO_SERVER_HEADER_READ_TIMEOUT`<br>`server.header_read_timeout` | text | `30s` | How long a client may take to send a request's headers, or leave a connection idle between requests; 1s to 10m. It never cuts off a reply in progress. |
| `KAESO_SERVER_BODY_READ_TIMEOUT`<br>`server.body_read_timeout` | text | `30s` | How long the gateway waits for the next part of a request body before it refuses the request with 400; 1s to 10m. |
| `KAESO_SERVER_BODY_READ_DEADLINE`<br>`server.body_read_deadline` | text | `60s` | How long the gateway waits for a whole request body, however steadily its parts arrive, before it refuses the request with 400; 1s to 1h. A 32 MiB body, the model API's default limit, arrives in time at 4.5 Mbit/s; raise it for apps on slower links. |
| `KAESO_SERVER_MAX_CONNECTIONS`<br>`server.max_connections` | integer | `4096` | Connections the gateway serves at once, from apps or a proxy in front. Further ones wait in the operating system's queue until one closes. The default matches Linux's default listen queue, `net.core.somaxconn`. Each open stream also holds a connection to its provider, so at startup the gateway raises its open-file limit as far as the system allows and warns when it stays below twice this number plus 256. `kaeso_connections_open` against `kaeso_connections_max` shows how close a gateway is to it ([metrics](monitoring.md#metrics)). |

On a loopback `http` address, such as `http://localhost:8080`, the session cookie goes without `Secure` and the `__Host-` prefix, so the console works over plain HTTP on your computer.

### Browser apps

| Variable<br>TOML key | Type | Default | What it does |
| --- | --- | --- | --- |
| `KAESO_CORS_ALLOWED_ORIGINS`<br>`cors.allowed_origins` | text | — | Comma-separated origins of web apps that may call the model API from a browser, such as `https://app.example.com,http://localhost:5173`. Only these get CORS headers, only on `/v1`, `/v1beta` and `/v2`, and `*` stops the gateway at startup. |
| `KAESO_CORS_ALLOWED_HEADERS`<br>`cors.allowed_headers` | text | — | Comma-separated header names that browser apps on those origins may send beyond the SDKs' own, such as `x-plan` for an [alias route](../concepts/alias-routes.md) that routes on it. Names are lowercased; `*`, a name that isn't a header name, `cookie`, `forwarded` and `x-forwarded-…` stop the gateway at startup. |

Without this setting, Kaeso sends no CORS headers. The [model API](../api/model-api.md) explains how a browser app calls Kaeso.

### Databases

| Variable<br>TOML key | Type | Default | What it does |
| --- | --- | --- | --- |
| `KAESO_POSTGRES_URL`<br>`postgres.url` | text, secret | required | PostgreSQL connection URL. |
| `KAESO_POSTGRES_POOL_SIZE`<br>`postgres.pool_size` | integer | `20` | Size of each gateway instance's PostgreSQL connection pool, at least 1. Background jobs open up to 11 connections of their own outside it while they run, and each release check an instance admin starts one more. PostgreSQL's `max_connections` must cover both, for every instance. |
| `KAESO_POSTGRES_TCP_KEEPALIVE`<br>`postgres.tcp_keepalive` | text | `0` | How long a PostgreSQL connection may be silent before the gateway sends TCP keepalive probes, then one at each such interval; 1s to 1h, or `0` for none. `10s` suits PostgreSQL that fails over ([several gateways](scaling.md#when-postgresql-fails-over)). |
| `KAESO_POSTGRES_TCP_USER_TIMEOUT`<br>`postgres.tcp_user_timeout` | text | `0` | How long data or keepalive probes the gateway sent to PostgreSQL may go unanswered before it closes the connection; 1s to 1h, or `0` for the system's limit, about 15 minutes. A long statement on a server that answers is never cut; `30s` suits PostgreSQL that fails over. |
| `KAESO_CLICKHOUSE_URL`<br>`clickhouse.url` | text, secret | — | ClickHouse HTTP URL with user and password, such as `http://kaeso:secret@clickhouse:8123`. Unset or empty turns request logs off. |
| `KAESO_CLICKHOUSE_DATABASE`<br>`clickhouse.database` | text | `kaeso` | ClickHouse database for request logs, of letters, digits and `_`. The gateway creates it when it is missing. |
| `KAESO_CLICKHOUSE_READ_TIMEOUT`<br>`clickhouse.read_timeout` | text | `120s` | How long a read of the request logs or their analytics waits for ClickHouse before it fails; 1s to 1h. A ClickHouse that stops answering then holds no console request for good. Raise it if long analytics ranges on a large install need more time. |
| `KAESO_VALKEY_URL`<br>`valkey.url` | text, secret | required | Valkey (or Redis) URL with the password, such as `redis://:secret@valkey:6379`. |
| `KAESO_VALKEY_KEY_PREFIX`<br>`valkey.key_prefix` | text | `kaeso:` | Prefix of every Valkey key and channel, to share one Valkey between installs that trust each other. |
| `KAESO_VALKEY_CA`<br>`valkey.ca` | text | unset | PEM of the authority that signed the Valkey server's certificate, for a `rediss://` URL whose authority is private, as a managed database's often is. |

The gateway checks a pooled PostgreSQL connection before each use, for at most 2 seconds. One that doesn't answer, as after a failover that left the old server's connections hanging, is closed together with every connection opened before it, and the request gets a new connection: it waits those 2 seconds once instead of failing. Connections are replaced after 30 minutes, so a gateway reaches a server's new address, and after 5 idle minutes. When the connection breaks while a request reads who is signed in or what they may do in an organization, the gateway reads once more on another connection; it never sends a write twice, since PostgreSQL may have carried it out before the answer was lost.

After a failover, the old primary may come back as a standby that answers but takes no writes. The gateway keeps no new connection to a server whose `transaction_read_only` is `on`: a request waits up to 5 seconds for one that takes writes, then gets a 503. The first write PostgreSQL refuses as read-only gets a 503 too. Once a write is refused or a new connection finds the server read-only, the gateway replaces every connection opened before, so the next writes reach the new primary as soon as its address does.

A server whose host or network vanishes while a statement runs sends nothing more, not even an error, and by default the statement waits for good. With `KAESO_POSTGRES_TCP_KEEPALIVE` and `KAESO_POSTGRES_TCP_USER_TIMEOUT` set, such as to `10s` and `30s`, TCP ends that connection after the user timeout, and the request gets a 503. Turn both on where PostgreSQL fails over to another host. They are off by default because they cost every statement. The gateway then opens each PostgreSQL connection itself and hands it to its database library through a socket in memory. With PostgreSQL on the same host, that measured about 75 to 160 microseconds more a round trip, and half the statements a second under load. A model request rarely reaches PostgreSQL, so the console and background jobs pay most of it. Behind PgBouncer or another proxy, the timeouts see only the proxy, so they end a connection only when the proxy itself vanishes. Both apply on Linux, where Kaeso's images run; a gateway built for macOS or Windows ignores them.

### Master keys

| Variable<br>TOML key | Type | Default | What it does |
| --- | --- | --- | --- |
| `KAESO_MASTER_KEYS`<br>`master_keys` | text, secret | required | Master keys as `id:base64,…`, the active key first. `kaeso-gateway master-key generate` makes one ([backups and master keys](backups.md)). |
| `KAESO_SETUP_EMAIL`<br>`setup.email` | text | unset | While no user exists, every start of the gateway emails the one-time setup link to this address, for installs with no shell to run `kaeso-gateway setup-link` in. Every link emailed works until set-up is done or `kaeso-gateway setup-link` prints a new one, also when several gateways start together; needs `mail.transport` `smtp` ([the first start](how-it-works.md#the-first-start)). |

### Email

| Variable<br>TOML key | Type | Default | What it does |
| --- | --- | --- | --- |
| `KAESO_SMTP_HOST`<br>`smtp.host` | text | — | SMTP server. Required unless `mail.transport` is `log`. |
| `KAESO_SMTP_PORT`<br>`smtp.port` | integer | `587` | SMTP port. |
| `KAESO_SMTP_TLS`<br>`smtp.tls` | text | `starttls` | `starttls`, `tls` for implicit TLS (usually port 465), or `none` for a local mail catcher only. |
| `KAESO_SMTP_USER`<br>`smtp.user` | text | — | SMTP user name, if the server needs one. The user and the password go together: either one alone stops the gateway at startup. |
| `KAESO_SMTP_PASSWORD`<br>`smtp.password` | text, secret | — | SMTP password. |
| `KAESO_SMTP_FROM`<br>`smtp.from` | text | `Kaeso <kaeso@localhost>` | Sender of every email. `compose.yaml` sets `Kaeso <kaeso@` and your domain. |
| `KAESO_MAIL_TRANSPORT`<br>`mail.transport` | text | `smtp` | `smtp`, or `log` to only log the kind of each email, never its recipient or content. |

### Sign-in

These settings turn passwords and sign-in links on or off for the whole install. The console shows them, and a method turned off here can't be turned on there. Single sign-on has no install setting: it works for an organization once its admin connects an identity provider ([sign-in and single sign-on](sign-in.md)).

| Variable<br>TOML key | Type | Default | What it does |
| --- | --- | --- | --- |
| `KAESO_AUTH_PASSWORD`<br>`auth.password` | bool | `true` | Allow sign-in with email and password. |
| `KAESO_AUTH_MAGIC_LINK`<br>`auth.magic_link` | bool | `true` | Allow sign-in with a link sent by email. |
| `KAESO_AUTH_DEMO_USER`<br>`auth.demo_user` | text | — | Turns the install into a public, read-only demo: the email of an existing user that every visitor is signed in as. Each visitor sees only their own session, nothing can be changed, and the model API and MCP are off ([run a public demo](installation.md#run-a-public-demo)). |
| `KAESO_AUTH_OIDC_ALLOW_PRIVATE_NETWORKS`<br>`auth.oidc_allow_private_networks` | bool | `false` | Allow OIDC requests and SAML metadata reads to private and loopback addresses, for an identity provider on your own network. Turn it on only where organization admins may reach your internal network through the gateway. Link-local and cloud metadata addresses, such as `169.254.169.254`, stay refused. |

### Legal pages

Set these when your install is public and the law where you run it asks for a legal notice or a privacy policy. The console links each page that is set on its sign-in pages and in the menu at the foot of the sidebar, in a new tab. Without them, it links none.

| Variable<br>TOML key | Type | Default | What it does |
| --- | --- | --- | --- |
| `KAESO_LEGAL_IMPRINT_URL`<br>`legal.imprint_url` | text | — | The `https` address of your legal notice (imprint), such as `https://example.com/imprint`. |
| `KAESO_LEGAL_PRIVACY_URL`<br>`legal.privacy_url` | text | — | The `https` address of your privacy policy, such as `https://example.com/privacy`. |

### Search engines

The console's server reads this setting too, from its environment, so set `KAESO_SEARCH_ENGINES` for the gateway and the console alike, never the TOML key alone, which reaches only the gateway. `compose.yaml` passes the variable in `.env` to both, the Helm chart takes `searchEngines`, and each platform template sets it in one place ([managed platforms](platforms/index.md#what-every-path-keeps)). [Search engines](domains-and-tls.md#search-engines) shows what crawlers get either way.

| Variable<br>TOML key | Type | Default | What it does |
| --- | --- | --- | --- |
| `KAESO_SEARCH_ENGINES`<br>`search_engines` | bool | `false` | Let search engines and AI crawlers index the console's sign-in page, and nothing else. Off, `robots.txt` and an `X-Robots-Tag` on every response ask them to keep the whole install out. Anything but a bool stops the gateway and the console at startup. |

### API key failures

| Variable<br>TOML key | Type | Default | What it does |
| --- | --- | --- | --- |
| `KAESO_KEY_FAILURES_PER_ADDRESS`<br>`key_failures.per_address` | integer | `100` | Failed lookups of API keys and agents' access tokens allowed per client address and window, on both APIs and the MCP server together. `0` turns the throttle off ([API key throttling](#api-key-throttling)). |
| `KAESO_KEY_FAILURES_WINDOW`<br>`key_failures.window` | text | `1m` | The window of `key_failures.per_address`, 1s to 1h. A blocked address waits at most this long. |

### KPMR

The gateway keeps its model data current from [KPMR](../kpmr/index.md), the Kaeso Provider & Model Registry.

| Variable<br>TOML key | Type | Default | What it does |
| --- | --- | --- | --- |
| `KAESO_KPMR_SYNC`<br>`kpmr.sync` | bool | `true` | Fetch the model data from KPMR, the Kaeso Provider & Model Registry. Off for installs without internet; the built-in snapshot is used. |
| `KAESO_KPMR_URL`<br>`kpmr.url` | text | `https://kpmr.kaeso.app/v1/catalogue` | Where the KPMR catalogue is fetched from, KPMR or a mirror: `https`, or `http` on localhost; redirects must stay on its host and `https`, at most 3. |
| `KAESO_KPMR_INTERVAL`<br>`kpmr.interval` | text | `auto` | How often KPMR is asked for changes: `auto` follows the catalogue's `refresh_seconds` within 5 minutes to 24 hours, or a duration of at least 5 minutes, such as `6h`. A shorter one stops the gateway at startup. |
| `KAESO_KPMR_PUBLIC_KEYS`<br>`kpmr.public_keys` | text | — | Comma-separated keys to trust besides KPMR's built-in ones, each `<key id>:<base64 Ed25519 public key>` or `<key id>:ml-dsa-87:<base64 ML-DSA-87 public key>`; a catalogue needs a valid signature of every algorithm listed under its key id, so KPMR's ML-DSA-87 key added as `kpmr-2026-10:ml-dsa-87:…` makes that signature required. |

### Exchange rates

The gateway fetches the European Central Bank's reference rates for [currencies](../concepts/currencies.md) other than US dollars. Instance admins turn the fetch off in the console.

| Variable<br>TOML key | Type | Default | What it does |
| --- | --- | --- | --- |
| `KAESO_EXCHANGE_RATES_URL`<br>`exchange_rates.url` | text | `https://www.ecb.europa.eu/stats/eurofxref/` | The folder the ECB's euro reference rates are fetched from, the ECB's own or a mirror holding `eurofxref-daily.xml` and `eurofxref-hist-90d.xml`: `https`, or `http` on localhost, ending in `/`. |

### Updates

`updates.channel` only seeds a new install. After that, instance admins change it under **Instance** › **Updates**, where they also set the update window ([upgrades](upgrades.md)). `updates.check` is read on every check. With the updater and `updates.check` on, new releases always install by themselves in the update window; with it off, the gateway talks to no release server and installs nothing by itself. The gateway skips `updates.mode` and `KAESO_UPDATES_MODE`, which earlier releases read, and logs a warning to remove them.

| Variable<br>TOML key | Type | Default | What it does |
| --- | --- | --- | --- |
| `KAESO_UPDATES_CHECK`<br>`updates.check` | bool | `true` | Look for new Kaeso releases every 5 minutes. |
| `KAESO_UPDATES_CHANNEL`<br>`updates.channel` | text | `stable` | The releases offered: `stable`, or `prerelease` for pre-releases too. |
| `KAESO_UPDATES_RELEASES_URL`<br>`updates.releases_url` | text | `https://update.kaeso.app/v1/releases.json` | Where the list of releases comes from: update.kaeso.app, or a mirror that answers like GitHub's releases API. |
| `KAESO_UPDATES_INSTALLED_WITH`<br>`updates.installed_with` | text | `compose` | How Kaeso was installed: `compose`, with the installer or Docker Compose, or `helm`, which the [Helm chart](platforms/kubernetes.md) sets. The console's **Updates** page shows the commands for it. |
| `KAESO_USAGE_REPORT`<br>`usage_report` | bool | — | The anonymous [usage report](usage-report.md), once a day after a release check. Unset, nothing is sent until an instance admin agrees in the console; `on` sends it without asking, for installs nobody signs in to; `off` never sends it and doesn't ask. With `updates.check` off, it isn't sent either. |
| `KAESO_FEEDBACK`<br>`feedback` | bool | `true` | Offer **Send feedback** in the console's account menu; the gateway forwards each message, signed, to the release server ([feedback from the console](feedback.md)). Off hides it; so does `updates.check` being off. Instance admins also turn it off in the console. |
| `KAESO_UPDATER_URL`<br>`updater.url` | text | `http://updater:8081` | Address of the updater. |
| `KAESO_UPDATER_TOKEN`<br>`updater.token` | text, secret | — | The token the gateway and the updater share, at least 32 characters. Without it, the gateway never calls the updater. |

### Provider calls

| Variable<br>TOML key | Type | Default | What it does |
| --- | --- | --- | --- |
| `KAESO_PROVIDERS_OPENAI_BASE_URL`<br>`providers.openai.base_url` | text | `https://api.openai.com` | Base URL of the OpenAI API. |
| `KAESO_PROVIDERS_ANTHROPIC_BASE_URL`<br>`providers.anthropic.base_url` | text | `https://api.anthropic.com` | Base URL of the Anthropic API. |
| `KAESO_PROVIDERS_DEEPSEEK_BASE_URL`<br>`providers.deepseek.base_url` | text | `https://api.deepseek.com` | Base URL of the DeepSeek API. |
| `KAESO_PROVIDERS_XAI_BASE_URL`<br>`providers.xai.base_url` | text | `https://api.x.ai` | Base URL of the SpaceX API. |
| `KAESO_PROVIDERS_TOGETHERAI_BASE_URL`<br>`providers.togetherai.base_url` | text | `https://api.together.ai` | Base URL of the Together AI API. |
| `KAESO_PROVIDERS_GROQ_BASE_URL`<br>`providers.groq.base_url` | text | `https://api.groq.com/openai` | Base URL of the Groq API. |
| `KAESO_PROVIDERS_OPENROUTER_BASE_URL`<br>`providers.openrouter.base_url` | text | `https://openrouter.ai/api` | Base URL of the OpenRouter API. |
| `KAESO_PROVIDERS_MISTRAL_BASE_URL`<br>`providers.mistral.base_url` | text | `https://api.mistral.ai` | Base URL of the Mistral API. |
| `KAESO_PROVIDERS_VERCEL_BASE_URL`<br>`providers.vercel.base_url` | text | `https://ai-gateway.vercel.sh` | Base URL of the Vercel API. |
| `KAESO_PROVIDERS_COHERE_BASE_URL`<br>`providers.cohere.base_url` | text | `https://api.cohere.ai/compatibility` | Base URL of the Cohere API. |
| `KAESO_PROVIDERS_OLLAMA_CLOUD_BASE_URL`<br>`providers.ollama-cloud.base_url` | text | `https://ollama.com` | Base URL of the Ollama Cloud API. |
| `KAESO_PROVIDERS_MOONSHOTAI_BASE_URL`<br>`providers.moonshotai.base_url` | text | `https://api.moonshot.ai` | Base URL of the Moonshot API. |
| `KAESO_PROVIDERS_ALIBABA_BASE_URL`<br>`providers.alibaba.base_url` | text | `https://ap-southeast-1.maas.qwencloudapi.com/compatible-mode` | Base URL of the QwenCloud API. |
| `KAESO_PROVIDERS_CEREBRAS_BASE_URL`<br>`providers.cerebras.base_url` | text | `https://api.cerebras.ai` | Base URL of the Cerebras API. |
| `KAESO_PROVIDERS_ZAI_BASE_URL`<br>`providers.zai.base_url` | text | `https://api.z.ai/api/anthropic` | Base URL of the Z.ai API. |
| `KAESO_PROVIDERS_MINIMAX_BASE_URL`<br>`providers.minimax.base_url` | text | `https://api.minimax.io/anthropic` | Base URL of the MiniMax API. |
| `KAESO_PROVIDERS_ELEVENLABS_BASE_URL`<br>`providers.elevenlabs.base_url` | text | `https://api.elevenlabs.io` | Base URL of the ElevenLabs API. |
| `KAESO_PROVIDERS_GOOGLE_BASE_URL`<br>`providers.google.base_url` | text | `https://generativelanguage.googleapis.com` | Base URL of the Google AI Studio API. |
| `KAESO_PROVIDERS_GEMINI_AGENT_PLATFORM_BASE_URL`<br>`providers.gemini-agent-platform.base_url` | text | `https://aiplatform.googleapis.com` | Base URL of the Gemini Enterprise Agent Platform API. |
| `KAESO_PROVIDERS_FIREWORKS_AI_BASE_URL`<br>`providers.fireworks-ai.base_url` | text | `https://api.fireworks.ai/inference` | Base URL of the Fireworks AI API. |
| `KAESO_PROVIDERS_NEBIUS_BASE_URL`<br>`providers.nebius.base_url` | text | `https://api.tokenfactory.nebius.com` | Base URL of the Nebius Token Factory API. |
| `KAESO_PROVIDERS_SAMBANOVA_BASE_URL`<br>`providers.sambanova.base_url` | text | `https://api.sambanova.ai` | Base URL of the SambaNova API. |
| `KAESO_PROVIDERS_SCALEWAY_BASE_URL`<br>`providers.scaleway.base_url` | text | `https://api.scaleway.ai` | Base URL of the Scaleway API. |
| `KAESO_PROVIDERS_HUGGINGFACE_BASE_URL`<br>`providers.huggingface.base_url` | text | `https://router.huggingface.co` | Base URL of the Hugging Face API. |
| `KAESO_PROVIDERS_NVIDIA_BASE_URL`<br>`providers.nvidia.base_url` | text | `https://integrate.api.nvidia.com` | Base URL of the NVIDIA API. |
| `KAESO_PROVIDERS_BASETEN_BASE_URL`<br>`providers.baseten.base_url` | text | `https://inference.baseten.co` | Base URL of the Baseten API. |
| `KAESO_PROVIDERS_SILICONFLOW_BASE_URL`<br>`providers.siliconflow.base_url` | text | `https://api.siliconflow.com` | Base URL of the SiliconFlow API. |
| `KAESO_PROVIDERS_STANDARDCOMPUTE_BASE_URL`<br>`providers.standardcompute.base_url` | text | `https://api.stdcmpt.com` | Base URL of the Standard Compute API. |
| `KAESO_PROVIDERS_CLOUDFLARE_AI_GATEWAY_BASE_URL`<br>`providers.cloudflare-ai-gateway.base_url` | text | `https://api.cloudflare.com` | Base URL of the Cloudflare AI Gateway API. |
| `KAESO_PROVIDERS_PERPLEXITY_BASE_URL`<br>`providers.perplexity.base_url` | text | `https://api.perplexity.ai` | Base URL of the Perplexity API. |
| `KAESO_PROVIDERS_TYPESAFE_BASE_URL`<br>`providers.typesafe.base_url` | text | `https://api.typesafe.ai` | Base URL of the TypeSafe API. |
| `KAESO_PROVIDERS_DEEPINFRA_BASE_URL`<br>`providers.deepinfra.base_url` | text | `https://api.deepinfra.com` | Base URL of the DeepInfra API. |
| `KAESO_PROVIDERS_UPSTAGE_BASE_URL`<br>`providers.upstage.base_url` | text | `https://api.upstage.ai` | Base URL of the Upstage API. |
| `KAESO_PROVIDERS_IONOS_BASE_URL`<br>`providers.ionos.base_url` | text | `https://openai.inference.de-txl.ionos.com` | Base URL of the IONOS AI Model Hub API. |
| `KAESO_PROVIDERS_NOVITA_AI_BASE_URL`<br>`providers.novita-ai.base_url` | text | `https://api.novita.ai/openai` | Base URL of the Novita AI API. |
| `KAESO_PROVIDERS_VOLCENGINE_BASE_URL`<br>`providers.volcengine.base_url` | text | `https://ark.cn-beijing.volces.com/api/v3` | Base URL of the Volcengine Ark API. |
| `KAESO_PROVIDERS_OVHCLOUD_BASE_URL`<br>`providers.ovhcloud.base_url` | text | `https://oai.endpoints.kepler.ai.cloud.ovh.net` | Base URL of the OVHcloud AI Endpoints API. |
| `KAESO_PROVIDERS_STEPFUN_AI_BASE_URL`<br>`providers.stepfun-ai.base_url` | text | `https://api.stepfun.ai` | Base URL of the StepFun API. |
| `KAESO_PROVIDERS_TENCENT_TOKENHUB_BASE_URL`<br>`providers.tencent-tokenhub.base_url` | text | `https://tokenhub.tencentmaas.com` | Base URL of the Tencent TokenHub API. |
| `KAESO_PROVIDERS_VENICE_BASE_URL`<br>`providers.venice.base_url` | text | `https://api.venice.ai/api` | Base URL of the Venice API. |
| `KAESO_PROVIDERS_AMAZON_BEDROCK_BASE_URL`<br>`providers.amazon-bedrock.base_url` | text | `https://bedrock-runtime.us-east-1.amazonaws.com` | Base URL of the Amazon Bedrock API. |
| `KAESO_PROVIDERS_AZURE_BASE_URL`<br>`providers.azure.base_url` | text | `https://openai.azure.com` | Where Kaeso sends every Azure request instead of each key's resource endpoint, such as an API gateway in front of Azure; unused while it is the default. |
| `KAESO_PROVIDERS_VOYAGE_BASE_URL`<br>`providers.voyage.base_url` | text | `https://ai.mongodb.com` | Base URL of the Voyage AI API. |
| `KAESO_PROVIDERS_JINA_BASE_URL`<br>`providers.jina.base_url` | text | `https://api.jina.ai` | Base URL of the Jina AI API. |
| `KAESO_PROVIDERS_FAL_BASE_URL`<br>`providers.fal.base_url` | text | `https://queue.fal.run` | Base URL of the fal API. |
| `KAESO_PROVIDERS_REPLICATE_BASE_URL`<br>`providers.replicate.base_url` | text | `https://api.replicate.com` | Base URL of the Replicate API. |
| `KAESO_PROVIDERS_DEEPGRAM_BASE_URL`<br>`providers.deepgram.base_url` | text | `https://api.deepgram.com` | Base URL of the Deepgram API. |
| `KAESO_PROVIDERS_CARTESIA_BASE_URL`<br>`providers.cartesia.base_url` | text | `https://api.cartesia.ai` | Base URL of the Cartesia API. |
| `KAESO_PROVIDERS_QIANFAN_BASE_URL`<br>`providers.qianfan.base_url` | text | `https://qianfan.baidubce.com/v2` | Base URL of the Baidu Qianfan API. |
| `KAESO_PROVIDERS_ASSEMBLYAI_BASE_URL`<br>`providers.assemblyai.base_url` | text | `https://sync.assemblyai.com` | Base URL of the AssemblyAI API. |
| `KAESO_AWS_AMBIENT_CREDENTIALS`<br>`aws.ambient_credentials` | bool | `false` | Let instance admins add Amazon Bedrock keys that sign in as the gateway's own AWS identity: its `AWS_*` environment, web identity token, ECS or EKS container role or EC2 instance role, optionally assuming another role. Off by default, since such a key lets an organization use the gateway's role. |
| `KAESO_UPSTREAM_CONNECT_TIMEOUT`<br>`upstream.connect_timeout` | text | `10s` | Time to connect to a provider, TCP and TLS; at most 24h. |
| `KAESO_UPSTREAM_REQUEST_TIMEOUT`<br>`upstream.request_timeout` | text | `600s` | Total time of a provider request that doesn't stream; at most 24h. |
| `KAESO_UPSTREAM_FIRST_BYTE_TIMEOUT`<br>`upstream.first_byte_timeout` | text | `60s` | Streaming: time to the provider's first byte; at most 24h. |
| `KAESO_UPSTREAM_STREAM_IDLE_TIMEOUT`<br>`upstream.stream_idle_timeout` | text | `300s` | Streaming: longest silence between two chunks; at most 24h. |

A model in a project's catalogue can set its own timeouts ([models and aliases](../console/models-and-aliases.md)), and a request can shorten them with `kaeso-timeout` ([timeouts](../api/model-api.md#timeouts)).

The gateway calls providers through the proxy in `HTTPS_PROXY` (or `HTTP_PROXY` for `http` base URLs, or `ALL_PROXY`) when its environment sets one, except for the hosts in `NO_PROXY`. The proxy sees the provider keys of `http` calls, so use `https` base URLs through it. Custom providers are the exception: the gateway calls them directly ([custom providers](#custom-providers)).

### Custom providers

| Variable<br>TOML key | Type | Default | What it does |
| --- | --- | --- | --- |
| `KAESO_CUSTOM_PROVIDERS_ENABLED`<br>`custom_providers.enabled` | bool | `true` | Let organization admins add their own providers, such as a self-hosted vLLM or an internal proxy ([custom providers](../console/custom-providers.md)). `false` refuses requests to the ones they added and keeps them. |
| `KAESO_CUSTOM_PROVIDERS_ALLOWED_NETWORKS`<br>`custom_providers.allowed_networks` | text | — | Comma-separated private, loopback or other non-public networks custom providers may reach, such as `10.0.0.0/8` or `127.0.0.1/32`. Plain `http` reaches only these. |

An organization admin chooses a custom provider's base URL, so the gateway guards where it connects. For every connection, it resolves the host's name and checks each address. It refuses private, loopback, link-local and cloud metadata addresses unless `KAESO_CUSTOM_PROVIDERS_ALLOWED_NETWORKS` lists their network. A name that later resolves to another address is checked again on the next connection. Link-local and cloud metadata addresses, such as `169.254.169.254`, stay refused even when a listed network covers them.

### MCP servers

| Variable<br>TOML key | Type | Default | What it does |
| --- | --- | --- | --- |
| `KAESO_MCP_SERVERS_ALLOWED_NETWORKS`<br>`mcp_servers.allowed_networks` | text | — | Comma-separated private, loopback or other non-public networks MCP servers may be reached on, such as `10.0.0.0/8`. Plain `http` reaches only these. |
| `KAESO_MCP_SERVERS_SYNC_INTERVAL`<br>`mcp_servers.sync_interval` | text | `15m` | How often the gateway asks each MCP server for its tools, to find new, changed and removed ones. At least a minute: a shorter one stops the gateway at startup. |
| `KAESO_MCP_PORTAL_RESPONSE_LIMIT`<br>`mcp_portal.response_limit` | text | `4MiB` | Largest answer to one tool call a project's MCP portal passes on. A larger one ends the call with an error. |
| `KAESO_MCP_PORTAL_CALL_TIMEOUT`<br>`mcp_portal.call_timeout` | text | `60s` | How long a project's MCP portal waits for an MCP server to finish a tool call. 1s to 1h. |

An organization admin chooses an MCP server's address, so the gateway guards it like a custom provider's: every connection, sign-in and metadata request included, is checked after DNS resolution, and private, loopback, link-local and cloud metadata addresses are refused unless `KAESO_MCP_SERVERS_ALLOWED_NETWORKS` lists their network. Redirects are never followed. Link-local and cloud metadata addresses stay refused even when a listed network covers them.

The gateway also follows no redirects from a custom provider, and calls it without the proxy in `HTTPS_PROXY`, because a proxy would resolve the name past these checks. Allow a network only where every organization admin may reach the servers in it through the gateway. For a vLLM on the same host as the gateway's containers, list the Docker network, such as `172.16.0.0/12`.

### Webhooks

| Variable<br>TOML key | Type | Default | What it does |
| --- | --- | --- | --- |
| `KAESO_WEBHOOKS_ALLOWED_NETWORKS`<br>`webhooks.allowed_networks` | text | — | Comma-separated private, loopback or other non-public networks [webhooks](../console/webhooks.md) may deliver to, such as `10.20.0.0/16`, over `http` or `https`. Other webhooks need a public `https` address. |

An organization admin chooses a webhook's address, so the gateway guards it like an MCP server's: every connection is checked after DNS resolution, private, loopback, link-local and cloud metadata addresses are refused unless a listed network covers them, and link-local and cloud metadata addresses stay refused even then. Deliveries go without the proxy in `HTTPS_PROXY` and follow no redirects.

### Guardrails

| Variable<br>TOML key | Type | Default | What it does |
| --- | --- | --- | --- |
| `KAESO_GUARDRAILS_ALLOWED_NETWORKS`<br>`guardrails.allowed_networks` | text | — | Comma-separated private, loopback or other non-public networks [guardrails](../console/guardrails.md) may be reached on, such as `10.0.0.0/8`. Plain `http` reaches only these. |

An organization admin chooses a guardrail's address, so the gateway guards it like an MCP server's: every connection is checked after DNS resolution, private, loopback, link-local and cloud metadata addresses are refused unless `KAESO_GUARDRAILS_ALLOWED_NETWORKS` lists their network, and redirects are never followed.

### Streams to apps

| Variable<br>TOML key | Type | Default | What it does |
| --- | --- | --- | --- |
| `KAESO_STREAMS_KEEPALIVE_INTERVAL`<br>`streams.keepalive_interval` | text | `15s` | After this long without output, write a keepalive into an open stream so proxies keep the connection ([long streams](domains-and-tls.md#long-streams)). `0s` turns these off; keepalives in place of content the app's format can't show still come ([streaming](../api/model-api.md#streaming)). Otherwise 1s to 300s. |
| `KAESO_STREAMS_MAX_DURATION`<br>`streams.max_duration` | text | `0s` | Longest time a streamed reply may run before the gateway ends it with an error event. `0s` sets no limit. |
| `KAESO_STREAMS_MAX_BYTES`<br>`streams.max_bytes` | text | `0` | Most bytes, such as `64MiB`, a streamed reply may write to the app before the gateway ends it with an error event. `0` sets no limit. |

### Reasoning continuity

| Variable<br>TOML key | Type | Default | What it does |
| --- | --- | --- | --- |
| `KAESO_CONTINUITY_REASONING_TTL`<br>`continuity.reasoning_ttl` | text | `1h` | How long the gateway keeps a model's reasoning before a tool call for an OpenAI Chat Completions or Gemini app whose model speaks another format. For an OpenAI Responses app that doesn't send `store: false`, it keeps the reasoning before a tool call, and the text where the project allows responses stored at the provider. Encrypted under the master key and given back only to requests with the same API key. `0s` turns it off; otherwise 1m to 24h. |

[Format translation](../concepts/format-translation.md#chat-completions) explains how the gateway keeps it.

### Response cache

| Variable<br>TOML key | Type | Default | What it does |
| --- | --- | --- | --- |
| `KAESO_RESPONSE_CACHE_ENABLED`<br>`response_cache.enabled` | bool | `true` | Let projects turn on the [response cache](../console/response-cache.md). `false` keeps it off in every project and stores nothing. |
| `KAESO_RESPONSE_CACHE_MAX_ENTRY_SIZE`<br>`response_cache.max_entry_size` | text | `1MiB` | Largest reply the cache keeps. A larger one is still served, but not cached. |
| `KAESO_RESPONSE_CACHE_MEMORY_SHARE`<br>`response_cache.memory_share` | integer | `50` | Percent of Valkey's `maxmemory` above which the cache stores no new replies, so limit counters always have room; 1 to 90. Ignored when Valkey sets no `maxmemory`. |

Cached replies live in Valkey until their project's time runs out. The packaged Valkey refuses writes when it is full, so give it more memory with `VALKEY_MAXMEMORY` before you raise the share.

### Request and response bodies

| Variable<br>TOML key | Type | Default | What it does |
| --- | --- | --- | --- |
| `KAESO_BODY_LIMITS_MODEL_API`<br>`body_limits.model_api` | text | `32MiB` | Largest request body of the model API and of the Playground's chat requests. It matches Anthropic's 32 MB request limit, so long agent conversations with images and documents fit; lower it to keep each request's memory small. A body sent with `Content-Encoding: gzip` or `zstd` counts at its decoded size, against this limit and the image and audio limits alike. |
| `KAESO_BODY_LIMITS_IMAGES`<br>`body_limits.images` | text | `64MiB` | Largest request body of the image endpoints and the Playground's image requests, uploads included. OpenAI takes up to 16 images of 50 MB each in one edit; raise it for large uploads, and keep the memory of each request in mind, since an upload is held while it is translated. |
| `KAESO_BODY_LIMITS_AUDIO`<br>`body_limits.audio` | text | `26MiB` | Largest request body of the transcription and translation endpoints, the Playground's transcriptions and every upload to the ElevenLabs endpoints, such as speech to text and the voice changer, the upload included. OpenAI takes audio files of up to 25 MB; raise it for providers that take larger files, such as Groq's 100 MB on its paid tier, and keep in mind that an upload is held while it is translated. |
| `KAESO_BODY_LIMITS_DECISIONS`<br>`body_limits.decisions` | text | `64MiB` | Largest request body of the decision endpoints, `/v1/decisions`, `/v1/systemone` and `/v1beta/decisions`, images included. Gemini takes up to 100 MB of inline media and TypeSafe 32 MiB; a body is held while it is translated. |
| `KAESO_BODY_LIMITS_IN_FLIGHT`<br>`body_limits.in_flight` | text | `512MiB` | Memory the model API and the Playground may use at once to translate requests, estimated from each body as received and from its messages, blocks and tools. A request holds its estimate while it's decoded and encoded, then until it ends only what stays allocated: its decoded request with its messages, blocks, tools and token ids, a second copy of it while the provider may still be asked to count its input tokens, the body sent to the provider until it answers, and, while content is logged, its body's size again for its log entry. One key holds at most a quarter, and a request larger than that takes the quarter. A request that finds no room within 10 seconds gets 503 with `Retry-After: 10`, or 529 in the Anthropic format. Providers' answers have as much again of their own: an answer read whole, or a stream as it arrives, holds four times its size until its request ends. An answer that finds no room within 10 seconds gets 503, and a stream that would hold more than all of it ends with an error event. |
| `KAESO_BODY_LIMITS_PLATFORM_API`<br>`body_limits.platform_api` | text | `1MiB` | Largest request body of the Platform API, the Playground's speech, sound, music and video prompts included; its chats, images and transcripts take the model API's limits. |
| `KAESO_BODY_LIMITS_PROVIDER_RESPONSE`<br>`body_limits.provider_response` | text | `128MiB` | Largest response body the gateway reads from a provider when it doesn't stream. A larger one fails the request with 502. |

### Request logs

| Variable<br>TOML key | Type | Default | What it does |
| --- | --- | --- | --- |
| `KAESO_LOGS_BUFFER_SIZE`<br>`logs.buffer_size` | text | `256MiB` | Memory for request log rows that wait for ClickHouse. Beyond it, the oldest rows are dropped. |
| `KAESO_LOGS_FLUSH_INTERVAL`<br>`logs.flush_interval` | text | `1s` | How often the gateway writes waiting rows to ClickHouse. |
| `KAESO_LOGS_FLUSH_ROWS`<br>`logs.flush_rows` | integer | `5000` | Write waiting rows as soon as this many wait, at least 1. |

### Usage spool

| Variable<br>TOML key | Type | Default | What it does |
| --- | --- | --- | --- |
| `KAESO_USAGE_SPOOL_DIR`<br>`usage.spool_dir` | text | `/var/lib/kaeso/spool` | Folder where the gateway journals the usage it hasn't written to PostgreSQL yet, for the next gateway that starts after it stopped or was killed: an absolute path, or `off`. |

The gateway writes the usage it counted to PostgreSQL every 10 seconds, and every second once it is stopping. Until then, every request's usage also goes to a journal in this folder within 50 milliseconds, synced to disk, in a folder of the gateway's own that it holds locked while it runs. At the end of a stop it keeps trying PostgreSQL for up to 10 seconds, beside the last request log write. Usage PostgreSQL still hasn't taken then, because it is unreachable or a write conflicts, stays in the journal. A gateway that is killed, by `SIGKILL` or for running out of memory, leaves its journal too and loses at most the usage of its last 50 milliseconds. The next gateway that starts with the folder writes what gateways that are gone left there, in the background, and removes their journals; the journal of a gateway that still runs stays its own. PostgreSQL keeps the id of every usage write for 30 days, so usage that two gateways write, or that a gateway wrote just before it stopped, counts once. While PostgreSQL is unreachable, the usage counted meanwhile waits as one write, so the journal grows with the number of projects, keys and models in use, not with the number of requests.

| Template | Spool |
| --- | --- |
| Compose package, Coolify, Dokploy, CapRover | The volume `kaeso_gateway_spool` (CapRover: `<app>-gateway-spool`), shared by every gateway |
| [Kubernetes](platforms/kubernetes.md#usage-spool) | A folder of the pod's own, unless `gateway.usageSpool.existingClaim` names a claim |
| AWS, Google Cloud, Fly.io, Render, Railway, DigitalOcean | `off`: no disk there outlives the instance. Attach a volume and point the folder at it to turn it on |

With the spool off, or a folder the gateway can't write, usage PostgreSQL hasn't taken at the end of a stop is lost, and a gateway that is killed loses the usage of up to its last 10 seconds. The gateway logs how many rows and counts them in `kaeso_usage_rows_dropped_total`, and one that can't write the folder says so in its log at every start ([metrics](monitoring.md#metrics)). Spool files hold usage counts with project, key and member ids, never request content.

### Traces

The gateway can send a trace of each model request and MCP tool call to an OpenTelemetry collector ([traces](monitoring.md#traces)).

| Variable<br>TOML key | Type | Default | What it does |
| --- | --- | --- | --- |
| `KAESO_OTEL_ENDPOINT`<br>`otel.endpoint` | text | — | The OTLP/HTTP address of a collector, such as `http://otel-collector:4318`. The gateway sends JSON to its `/v1/traces`, or to the address itself when it ends in `/v1/traces`, through the proxy in `HTTPS_PROXY` when one is set. Unset or empty sends no traces. |
| `KAESO_OTEL_HEADERS`<br>`otel.headers` | text, secret | — | Headers for the collector, as `name=value` pairs separated by commas, such as `authorization=Bearer%20<token>`. A value may be percent-encoded, as in `OTEL_EXPORTER_OTLP_HEADERS`. |
| `KAESO_OTEL_SERVICE_NAME`<br>`otel.service_name` | text | `kaeso-gateway` | The traces' `service.name`. |
| `KAESO_OTEL_CONTENT`<br>`otel.content` | bool | `false` | Adds the prompt and the reply to the trace, only for requests whose content the request log keeps. Images, audio and files are never exported. |
| `KAESO_OTEL_SAMPLE_RATIO`<br>`otel.sample_ratio` | text | `1.0` | The share of requests without a `traceparent` that are traced, from `0` to `1`. A request with one follows the app's choice. |
| `KAESO_OTEL_BUFFER_SIZE`<br>`otel.buffer_size` | integer | `20000` | Spans that wait for the collector, at least 1. Beyond it, the oldest are dropped. |
| `KAESO_OTEL_FLUSH_INTERVAL`<br>`otel.flush_interval` | text | `5s` | How often the gateway sends waiting spans, from `100ms` to `5m`. A full batch of 512 goes at once. |

### Instance defaults

These settings only seed a new install. After that, instance admins change them under **Instance** › **General**, the retention under **Instance** › **Logging**, or through the Platform API. The stored values win.

| Variable<br>TOML key | Type | Default | What it does |
| --- | --- | --- | --- |
| `KAESO_INSTANCE_ORG_CREATION`<br>`instance.org_creation` | text | `instance_admins` | Who may create organizations: `instance_admins` or `everyone`. |
| `KAESO_INSTANCE_ACCOUNT_CREATION`<br>`instance.account_creation` | text | `invitation_only` | Who may create an account without an invitation: `invitation_only` or `everyone`. |
| `KAESO_INSTANCE_METADATA_RETENTION_DAYS`<br>`instance.metadata_retention_days` | integer | `90` | Days new organizations keep request log metadata, at least 1 and at most the maximum below. |
| `KAESO_INSTANCE_CONTENT_RETENTION_DAYS`<br>`instance.content_retention_days` | integer | `30` | Days new organizations keep request log content, at least 1 and never longer than metadata. |
| `KAESO_INSTANCE_MAX_METADATA_RETENTION_DAYS`<br>`instance.max_metadata_retention_days` | integer | `3650` | Longest metadata retention an organization may choose, at most 36500 days. |
| `KAESO_INSTANCE_MAX_CONTENT_RETENTION_DAYS`<br>`instance.max_content_retention_days` | integer | `3650` | Longest content retention an organization may choose, at most 36500 days. |
| `KAESO_INSTANCE_ORG_DELETION`<br>`instance.org_deletion` | bool | `true` | Whether organizations can be deleted. |
| `KAESO_INSTANCE_ORG_DELETION_GRACE_DAYS`<br>`instance.org_deletion_grace_days` | integer | `7` | Days a deleted organization stays restorable and read-only before it is removed for good, 1 to 90. |
| `KAESO_INSTANCE_TIMEZONE`<br>`instance.timezone` | text | `UTC` | The IANA time zone of a new install, such as `Europe/Berlin`: the console shows every time in it and the update window follows it. The setup page sets it to the first user's time zone; instance admins change it later in the instance settings. |

In the console, instance admins can also allow account and organization creation for some email domains only.

### Logging

| Variable<br>TOML key | Type | Default | What it does |
| --- | --- | --- | --- |
| `KAESO_LOG_LEVEL`<br>`log.level` | text | `info,sqlx=warn` | Log level or filter, such as `info` or `info,kaeso_server=debug`. |
| `KAESO_LOG_FORMAT`<br>`log.format` | text | `json` | `json` for structured logs, `text` for development. |

## Provider settings

Each provider has its own settings, named after its id: the TOML key `providers.<id>.<field>` and the variable `KAESO_PROVIDERS_<ID>_<FIELD>`, with the id in upper case and each `-` as `_`. Every provider Kaeso calls has one field, `base_url` ([provider calls](#provider-calls)). A base URL changes where requests go, not the catalogue: models and prices stay KPMR's for the provider's default region. So the costs and budgets of a provider pointed at another region, such as QwenCloud's China region (`alibaba-cn` in KPMR) or xAI's US endpoint, which costs 10% more, use the default region's prices. Set that region's prices as [overrides](../console/models-and-aliases.md#change-a-models-values) of the models you use. For Gemini Enterprise Agent Platform, the default calls each service account key's location at its own host; any other base URL, such as a Private Service Connect endpoint, serves every location as it is. For Amazon Bedrock, the default calls each key's region at its own runtime host; any other base URL, such as a VPC endpoint, serves every region as it is.

A provider id is lowercase letters and digits with single hyphens between them. A provider variable or table with any other id, or with the id of a provider Kaeso doesn't call, stops the gateway at startup. The message names it and lists the providers.

## API key throttling

The gateway counts failed lookups of API keys and agents' access tokens per client address in Valkey, on both APIs and the [MCP server](../api/mcp.md), so a client that guesses keys can't keep PostgreSQL busy. After `KAESO_KEY_FAILURES_PER_ADDRESS` failures within `KAESO_KEY_FAILURES_WINDOW`, the address is blocked until the window ends. Every key from it that isn't in memory, and every access token, then gets 429 with `Retry-After`, in the API's own format.

- Only well-formed keys that match no key count. A malformed value, a disabled or expired key, and an unknown key repeated within 30 seconds don't.
- Valid keys never count. A key the instance used in the last 30 seconds still works from a blocked address; other valid keys wait for the window to end.
- IPv6 addresses count per /64.
- Behind a proxy, the client address comes from `X-Forwarded-For` only when the proxy is in `KAESO_TRUSTED_PROXIES`. Otherwise every client shares the proxy's allowance.
- Docker Desktop, Colima and rootless Docker pass published ports through a proxy of their own. Caddy then sees every client at one address, and all clients share one allowance. To keep the limit per client, run Kaeso on Docker Engine with rootful networking.
- While Valkey can't be reached, failures aren't counted.

Each block adds to `kaeso_key_failure_blocks_total` and logs `too many failed API key lookups from one address` with the address ([health and metrics](monitoring.md)).

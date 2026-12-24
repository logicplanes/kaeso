---
title: Domains and TLS
description: Serve Kaeso on your domain with a certificate, or behind a proxy you already run.
order: 5
---

An install answers on one domain, unless you give the model API [a hostname of its own](#separate-hostname-for-the-model-api). Caddy gets the certificate, sends the APIs and the MCP server with its sign-in to the gateway, and sends every other path to the console.

## Set the domain

Set the domain in `.env` before the first start:

```bash title=".env"
KAESO_DOMAIN=kaeso.example.com
```

The public URL is `https://` and the domain. Setup links and emails use it, and so do the console's code samples while the model API has no hostname of its own.

Because the console and the APIs share one origin, there is no cross-origin traffic to set up. Only web apps on other origins that call the model API from a browser need [`KAESO_CORS_ALLOWED_ORIGINS`](configuration.md#browser-apps).

## Get a certificate

Caddy gets a certificate from a public certificate authority at its first start and renews it on its own. Before you start Kaeso:

1. Point the domain's DNS record at the server.
2. Open ports 80 and 443 to the internet.

HTTPS requests can fail for a minute while Caddy gets the certificate. Run `docker compose logs caddy` to see when it has one, or why it can't. After you fix the DNS record or the firewall, run `docker compose restart caddy`.

Caddy keeps its certificates in the `caddy_data` volume. With `KAESO_DOMAIN=localhost`, it signs one with its own local authority instead ([trying it on your computer](installation.md#trying-it-on-your-computer)).

## Key exchange

Caddy offers the hybrid post-quantum key exchange `X25519MLKEM768` first, which joins ML-KEM-768 to X25519, and then `x25519`, `secp256r1` and `secp384r1`. Browsers and SDKs that have ML-KEM use it, so a recording of their traffic can't be decrypted later with a quantum computer; every other client still connects. The gateway does the same for every connection it opens, to providers, KPMR, the update check, webhooks, MCP servers, identity providers and its databases.

Check what an address settles on with the same TLS settings the gateway uses:

```bash
docker compose exec gateway kaeso-instance tls check https://kaeso.example.com https://api.openai.com
```

It prints the TLS version, the key exchange, whether it is post-quantum and the key of the certificate. Without addresses, it checks every address the settings name: KPMR, the release feed, ClickHouse, Valkey, the trace collector, mail with implicit TLS and every provider's base URL. `--ca` adds a PEM file of authorities to trust, and `--require-post-quantum` makes it exit with 1 unless every address settled on a post-quantum key exchange. [`kaeso_tls_key_exchanges_total`](monitoring.md#metrics) counts the key exchanges of the connections the gateway opens. [Post-quantum cryptography](post-quantum.md) explains what this protects, what depends on others and how to check it.

## Use your own reverse proxy

To run Kaeso behind a proxy or load balancer you already have, turn off Caddy and publish the gateway and the console on the loopback address:

```yaml
services:
  caddy:
    profiles: [disabled]
  gateway:
    ports:
      - "127.0.0.1:8080:8080"
  console:
    ports:
      - "127.0.0.1:3000:3000"
```

Put this in `compose.override.yaml`, so an upgrade keeps it, and start Kaeso with `docker compose up -d --wait`. Without Caddy, nothing else waits for the gateway, so `--wait` is what makes Compose return only once it is healthy.

Then route these paths:

| Path | To |
| --- | --- |
| `/v1/`, `/v1beta/`, `/v2/`, `/platform/`, `/mcp`, `/mcp/`, `/oauth/`, `/ingest/` and `/.well-known/oauth-` | The gateway, port 8080 |
| Everything else | The console, port 3000 |

Agents sign in through `/oauth/` and `/.well-known/oauth-` and then call `/mcp` ([MCP server](../api/mcp.md)); MCP clients call a project's portal at `/mcp/<project id>`. A proxy that sends these paths to the console stops every agent from connecting.

Set up the proxy for Kaeso:

- Turn off response buffering for every path you send to the gateway, so streamed replies reach apps as they arrive, and the Playground's replies and the request log's [running requests](../console/request-logs.md#watch-running-requests) reach the console live.
- Pass WebSocket upgrades on `/v1/`, so apps can open realtime sessions with [ElevenLabs](../api/elevenlabs.md#realtime-sessions) and [OpenAI](../api/realtime.md).
- Let request bodies through up to the gateway's largest [body limit](configuration.md#request-and-response-bodies), 64 MiB by default, such as with nginx's `client_max_body_size`. The gateway answers a larger body with 413 in the app's format. It reads every body to its end before it answers, up to 1 GiB, also one it refuses unread, so a proxy that streams it, such as Traefik, passes the 413 or the refusal on.
- Pass `X-Forwarded-For`, and set `KAESO_TRUSTED_PROXIES` in `.env` to your proxy's exact address. The gateway believes the header only from there. By default, the Compose package trusts loopback and the `edge` network, `EDGE_SUBNET`. A proxy on the server that calls the ports above reaches the gateway from the first address of `EDGE_SUBNET`, `172.30.83.1` by default. Behind an untrusted proxy, logs and [API key throttling](configuration.md#api-key-throttling) see every client as the proxy, and [allowed networks](../console/api-keys.md#allowed-networks) check the proxy's address instead of the caller's.
- If people reach Kaeso at another address than `https://` and `KAESO_DOMAIN`, set `KAESO_PUBLIC_URL` in `.env` to that address.
- Let the proxy give up an idle connection to the gateway before the gateway does, or a request sent on one just then gets 502. The gateway keeps them for 620 seconds, longer than nginx and Traefik do. If you set [`KAESO_SERVER_HEADER_READ_TIMEOUT`](configuration.md#kaeso_server_header_read_timeout) for another reason, set `KAESO_SERVER_IDLE_TIMEOUT` too.
- Never route the metrics port, 9100.

To keep Caddy and let it serve plain HTTP to your proxy instead, give the installer a port as the domain and your proxy's address: `sh -s -- --domain :80 --public-url https://kaeso.example.com`. Caddy then answers on port 80 without a certificate, and the installer writes `KAESO_PUBLIC_URL` and a sender at that address to `.env`. Without `--public-url`, the address is `http://localhost` and the port.

### Connect a proxy that runs in Docker

When your proxy runs in Docker on the same server, connect it to Kaeso over a Docker network instead of published ports. Create a network for the proxy and Kaeso alone:

```bash
docker network create --subnet 172.30.84.0/24 kaeso-proxy
```

Then join the gateway and the console to it, with aliases that no other stack uses:

```yaml
services:
  caddy:
    profiles: [disabled]
  gateway:
    networks:
      kaeso-proxy:
        aliases: [kaeso-gateway]
  console:
    networks:
      kaeso-proxy:
        aliases: [kaeso-console]

networks:
  kaeso-proxy:
    external: true
```

Join your proxy's container to `kaeso-proxy` at a fixed address, such as `172.30.84.2`, set `KAESO_TRUSTED_PROXIES=172.30.84.2` in `.env`, and route to `kaeso-gateway:8080` and `kaeso-console:3000`. The aliases matter because Compose makes every service name a DNS name on each network it joins. On a network that other stacks share, `gateway` could reach another stack's container.

The updater keeps the gateway and the console on `kaeso-proxy` with the names and aliases they have there, but joins no network that no service of Kaeso is on yet ([what the updater may do](upgrades.md#what-the-updater-may-do)). After you add a network, run `docker compose up -d --wait` once yourself.

## Separate hostname for the model API

One hostname serves people and apps by default. Give the model API its own when the two need different access rules, such as an identity-aware proxy in front of the console: SDKs and coding tools can't sign in to one. Set its address beside the domain:

```bash title=".env"
KAESO_DOMAIN=kaeso.example.com
KAESO_API_URL=https://llm.example.com
```

`KAESO_API_URL` is a bare origin like the public URL, on another hostname. The gateway then decides by the hostname in a request's `Host`:

| Hostname | `/v1/`, `/v1beta/` and `/v2/` | Every other path |
| --- | --- | --- |
| `llm.example.com` | Served | 404 |
| `kaeso.example.com` | Served, until you turn it off | Served |
| Any other, such as a service name or an IP address | Served | Served |

The console's code samples, [`kaeso setup`](../cli/setup.md) and the `results_url` of a Message Batch name the new address. Everything else stays at the public URL: sign-in, emails, `kaeso login`, the Platform API, the MCP server, provisioning and what sources report.

> [!WARNING]
> The gateway goes by the hostname a request names. A proxy that puts another name into `Host` turns this check off; the proxy's own rules then have to keep the paths apart.

### With the bundled Caddy

1. Point the DNS record of `llm.example.com` at the server.
2. Add `KAESO_API_URL` to `.env`, and leave its hostname out of `KAESO_DOMAIN`.
3. Run `docker compose up -d --wait`.

Caddy gets a certificate of its own for the hostname and serves the three paths there. `curl https://llm.example.com/` then answers with 404 and "This address serves only the model API."

### With the Helm chart

`apiUrl` adds a second Ingress, and a second HTTPRoute when you use one, for the three paths:

```yaml title="values.yaml"
publicUrl: https://kaeso.example.com
apiUrl: https://llm.example.com
ingress:
  annotations:
    nginx.ingress.kubernetes.io/auth-url: https://access.example.com/oauth2/auth
  api:
    tls:
      secretName: llm-example-com-tls
```

The second Ingress takes none of `ingress.annotations`, so rules that keep people out of the console never reach your apps; its own go under `ingress.api.annotations`. Without `ingress.api.tls.secretName`, its certificate is in the Secret `<release>-api-tls`.

### With your own proxy

Route the new hostname's three paths to the gateway and refuse the rest, such as with nginx on the server:

```nginx
map $http_upgrade $connection_upgrade {
  default upgrade;
  "" "";
}

server {
  listen 443 ssl;
  server_name llm.example.com;
  client_max_body_size 64m;

  location ~ ^/(v1|v1beta|v2)(/|$) {
    proxy_pass http://127.0.0.1:8080;
    proxy_http_version 1.1;
    proxy_set_header Host $host;
    proxy_set_header X-Forwarded-For $proxy_add_x_forwarded_for;
    proxy_set_header Upgrade $http_upgrade;
    proxy_set_header Connection $connection_upgrade;
    proxy_buffering off;
    proxy_read_timeout 1h;
  }

  location / {
    return 404;
  }
}
```

Then put the identity-aware proxy in front of `kaeso.example.com` alone. These callers have no browser to sign in with, so let the ones you use through; Kaeso checks their own credentials:

| Path | Who calls it |
| --- | --- |
| `/platform/` | The `kaeso` command, platform keys and provisioning |
| `/mcp`, `/mcp/`, `/oauth/` and `/.well-known/oauth-` | Agents and MCP clients |
| `/ingest/` | Coding tools that report to a source |

Let nothing but the identity-aware proxy reach the console's hostname, with a tunnel or a firewall. Whoever reaches your server directly can put that hostname into a request themselves.

The [platform templates](platforms/index.md#settings-of-the-edge) that run `kaeso-edge` need `KAESO_API_URL` and `KAESO_PUBLIC_URL` on the edge too, and the new hostname as a second domain of the edge. Without them, the edge shows the console's pages at that hostname.

### Move your apps

1. Set `KAESO_API_URL` and start Kaeso again. Both addresses serve the model API now.
2. Run `kaeso setup` again on every machine that has coding tools. It moves each tool to the new address and keeps its key.
3. Change the base URL in your other apps to `https://llm.example.com/v1`, or to `https://llm.example.com` for the Anthropic and Gemini SDKs.
4. Set `KAESO_PUBLIC_URL_SERVES_API=false` in `.env`, or `publicUrlServesApi: false` in the chart's values, and start Kaeso again.

An app you missed then gets an error with status 421 that names the new address, in the format of the API it called.

## Search engines

An install asks search engines and AI crawlers to stay out until you let them in: they index none of its pages, and none is offered for training models or for an assistant's answers. Kaeso holds your provider keys and your organizations' data, so by default its address is nobody else's to find.

Set `KAESO_SEARCH_ENGINES=true` in `.env` and run `docker compose up -d --wait` when people should find your sign-in page by searching for it. Compose passes the variable to the gateway and the console, which both read it; the Helm chart and the platform templates set it in one place too ([configuration](configuration.md#search-engines)). The **General** page of the instance settings shows which way it is set.

| What crawlers get | Off, the default | On |
| --- | --- | --- |
| `/robots.txt` | Every path disallowed | `/sign-in` and the paths of the files that draw it, such as `/assets/`, allowed; every other path disallowed |
| `X-Robots-Tag: noindex, nofollow` | On every response | On every response but that page and the files that exist under those paths |
| `<meta name="robots" content="noindex, nofollow">` | In every page | In every page but the sign-in page |

When it's on, these still stay out:

- `/sign-in` with a query, since its `next` names the page someone was on.
- `/sign-up`. Only the Platform API says whether your install takes sign-ups, and crawlers may not ask it, so they would see a form that an install by invitation doesn't offer.
- `/`, which sends a signed-out visitor to the sign-in page, and every page of the console behind it.
- Shared links, which are meant for the people they were sent to.
- The APIs, the MCP server and its sign-in. The gateway answers `noindex` on every response, and on its own address its `robots.txt` disallows every path.

`robots.txt` names no crawler, so its rules hold for every crawler that reads it, search engines and AI crawlers alike, such as Googlebot, OpenAI's GPTBot and OAI-SearchBot, Anthropic's ClaudeBot, PerplexityBot and Common Crawl's CCBot. Crawlers keep their copy for a day at most, and the console lets them keep it for an hour.

These are requests that well-behaved crawlers follow, not access control: everything but the sign-in pages needs a sign-in anyway. A search engine that obeys `robots.txt` never fetches a disallowed page, so it never reads that page's `noindex` either. So when other sites link to your install, it may still list the bare address, without a title or any text from it. An assistant that opens a link because someone asked it to may ignore `robots.txt` for that one visit, and sees what any signed-out visitor sees.

## Long streams

Proxies and load balancers close connections that carry no bytes for a while, often after 60 or 100 seconds. A model that reasons before it answers can be silent for longer. So while a stream is open and nothing was written for `KAESO_STREAMS_KEEPALIVE_INTERVAL` (15 seconds by default), the gateway writes a keepalive that the app's SDK ignores:

- An SSE comment, `: keepalive`, for Chat Completions and Responses.
- A `ping` event for Anthropic Messages.

Keep the interval well below the shortest idle timeout on the way. The gateway sends the reply's headers as soon as the provider answers, before the first event. Its own limits for a stream are `KAESO_UPSTREAM_FIRST_BYTE_TIMEOUT` and `KAESO_UPSTREAM_STREAM_IDLE_TIMEOUT` ([provider calls](configuration.md#provider-calls)).

[Request flow](../concepts/request-flow.md) explains what happens when a stream breaks off or the app goes away.

## Next steps

- [Email](email.md): Connect an SMTP server so sign-in links and invitations arrive.
- [Health and metrics](monitoring.md): Check the install's health and scrape its metrics.

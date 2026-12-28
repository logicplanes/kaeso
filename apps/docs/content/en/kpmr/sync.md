---
title: Keeping model data current
description: How the gateway fetches KPMR's catalogue, how to sync at once, which signatures it trusts and how to run without internet access.
order: 1
---

The gateway keeps its model data current by itself: it asks KPMR for the catalogue on a schedule, checks the signature and applies what changed. You choose how often it asks, can fetch at once, and decide where it fetches from.

```mermaid
sequenceDiagram
  accTitle: Fetching the catalogue
  accDescr: The gateway asks KPMR for format 1 with the ETag it stored. KPMR answers that nothing changed, or sends a signed catalogue, which the gateway checks before it uses it.
  participant Gateway
  participant KPMR
  Gateway->>KPMR: GET /v1/catalogue?providers=…<br>Accept format 1, If-None-Match
  alt Nothing changed
    KPMR-->>Gateway: 304 Not Modified
  else New catalogue
    KPMR-->>Gateway: 200 with ETag and KPMR-Signature
    Gateway->>Gateway: Check the signature, read format 1
    Gateway->>Gateway: Apply prices, new and removed models
  else Format 1 not served
    KPMR-->>Gateway: 406 Not Acceptable
  end
```

## How often the gateway asks

A job checks every minute whether the gateway is due to ask KPMR again. `kpmr.interval` decides when it is ([configuration](../self-hosting/configuration.md#kpmr)):

| `kpmr.interval` | When the gateway asks |
| --- | --- |
| `auto`, the default | When the catalogue's `refresh_seconds` says, kept between 1 minute and 24 hours. KPMR asks for a minute and lists a new model within about five minutes of its provider, so a new model reaches the gateway about a minute after KPMR has it |
| A duration of at least `5m`, such as `6h` | At that interval, whatever the catalogue says |

After a failed attempt, the gateway tries again within an hour, even with a longer interval. When KPMR answers `503` or `429` with `Retry-After` in seconds, such as while it starts, the gateway asks again after that long instead, between 10 seconds and an hour. An unchanged catalogue costs a short `304` answer.

An interval below 5 minutes, such as `1m` or `0`, stops the gateway at startup, before it touches the databases. Earlier releases took any duration and fetched at most every 5 minutes; [upgrading](../self-hosting/upgrades.md#upgrading-to-070) says how an update with such a setting ends. The error names the setting and the fix:

```text wrap
KAESO_KPMR_INTERVAL (kpmr.interval) is 1m, and it must be `auto` or at least 5m: set KAESO_KPMR_INTERVAL=5m or longer, or `interval = "5m"` under `[kpmr]` in the configuration file, or remove it for `auto`
```

`kaeso-instance config check` prints the same error without starting the gateway ([the gateway keeps restarting](../self-hosting/troubleshooting.md#the-gateway-keeps-restarting)).

## Sync now

To fetch the catalogue at once, such as after KPMR fixed a price, choose **Sync now** on the **Model data** card under **Settings** › **Instance** › **System** ([instance administration](../console/instance-administration.md#check-the-system)), or run this on the server:

```bash
docker compose exec gateway kaeso-instance kpmr sync
```

It prints what changed, and every gateway of the install takes the new data:

```text
Applied new model data: 3 price changes, 0 models no longer listed, 0 listed again. Every gateway reloads it.
```

When KPMR has nothing new, it prints `The model data is current: KPMR has nothing new.` Both ways need `kpmr.sync` on. When the fetch fails, the command prints why.

## What the gateway applies

The request names the providers this version of Kaeso calls, asks for `application/vnd.kaeso.kpmr+json; version=1` and sends `User-Agent: kaeso-gateway`, without the version; no data from the install goes with it. It takes the catalogue compressed with Brotli or gzip (`Accept-Encoding: br, gzip`), with Brotli about a thirtieth of its size, and checks the signature over the unpacked body. Redirects must stay on the same host and may not leave `https`, at most three. A fetch that takes longer than 60 seconds, or a document over 64 MiB once unpacked, fails. When KPMR refuses the list of providers with `400`, the gateway asks once more without it and keeps the providers it calls.

When the gateway applies a new catalogue:

- **Prices and values change** for every project's models, except the fields a project [overrides](../console/models-and-aliases.md#change-a-models-values) and the prices it [pays itself](../concepts/currencies.md#project-prices).
- **Price changes and models no longer listed** go into the instance [audit log](../console/instance-administration.md#read-the-audit-log), and a price change also into the [audit log](../console/organizations-and-projects.md#read-the-audit-log) of each organization whose project pays the new price. A project keeps a model that KPMR stops listing, with its last known values.
- **A model entry it can't read** keeps the values the gateway had for it, and the gateway logs a warning that names it. Projects keep the model listed, and no webhook says it is gone. A model it can't read and never held stays out. The rest of the catalogue still applies.

If an attempt fails, the data in use stays, and **Settings** › **Instance** › **System** shows the error under **Model data**, with the status and KPMR's reason. To hear about a sync that keeps failing, alert on `kaeso_kpmr_last_attempt_failed` ([monitoring](../self-hosting/monitoring.md#metrics)).

## Signatures and trusted keys

KPMR signs every catalogue with Ed25519 and sends the signature in the `KPMR-Signature` header, as `keyid=<key id>, ed25519=<signature>`, over the exact bytes of the body. It can sign with ML-DSA-87 as well, the post-quantum signature of FIPS 204, and then also sends `KPMR-Signatures: ed25519=<key id>:<signature>, ml-dsa-87=<key id>:<signature>`; `KPMR-Signature` stays as it is for gateways and tools that predate it. The gateway trusts KPMR's built-in key, `kpmr-2026-10`, and the keys in `kpmr.public_keys`. Keys with the same id are one signer: a catalogue from that signer must carry a valid signature of each algorithm the gateway holds a key of under its id. So once you add KPMR's ML-DSA-87 key as `kpmr-2026-10:ml-dsa-87:<base64 key>`, a catalogue without its ML-DSA-87 signature is refused, as if it were unsigned ([post-quantum cryptography](../self-hosting/post-quantum.md)). The gateway refuses a catalogue that is unsigned, signed with a key it doesn't trust, or whose signature doesn't match, and keeps the data it has. While KPMR changes its key, `KPMR-Signature` holds one `keyid=…, ed25519=…` pair per key, and the catalogue passes when a key the gateway trusts signed it, so a gateway that knows only the old key keeps syncing.

The signature makes a mirror safe: it may serve the catalogue from anywhere, as long as it passes on KPMR's answer byte for byte with its `KPMR-Signature` header, such as a caching reverse proxy that keeps the headers. A static copy of the file has no signature header and is refused. If you run a registry of your own, add its public key to `kpmr.public_keys` as `<key id>:<base64 Ed25519 public key>`, and its ML-DSA-87 key under the same id as `<key id>:ml-dsa-87:<base64 key>`. With ML-DSA-87, the headers are about 6.5 KB: a mirror passes on both, and a proxy in front of it must take response headers that size, such as nginx with `proxy_buffer_size 16k`.

## Without internet access

Every release of Kaeso has a snapshot of the catalogue built in. A new install starts from it, and it stays in use while the gateway can't reach KPMR. For an install without internet access, choose one of these in the [configuration](../self-hosting/configuration.md#kpmr):

- `kpmr.sync = false` keeps the built-in snapshot. Each upgrade brings a newer one.
- `kpmr.url` pointed at a mirror on your network that passes on KPMR's answer byte for byte with its `KPMR-Signature` header, such as a caching reverse proxy; a static file is refused.

## Next steps

- [Configuration](../self-hosting/configuration.md#kpmr): Look up the `kpmr` settings.
- [Catalogue format](catalogue.md): See every field the gateway reads.
- [Models and aliases](../console/models-and-aliases.md): Add KPMR's models to a project and override their values.
- [Requirements](../self-hosting/requirements.md): See which connections an install makes, KPMR's among them.

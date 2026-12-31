---
title: Updates
description: How the gateway checks for releases, what a release carries, and how the updater verifies and applies one.
order: 5
---

The gateway finds releases and asks the updater to apply one; the updater verifies the release and switches the containers. [Upgrades](../../self-hosting/upgrades.md) covers what operators see. This page covers the protocol between the parts and the checks behind it.

```mermaid
flowchart TD
  accTitle: How an install learns about releases and updates
  accDescr: The gateway gets the list of releases from update.kaeso.app, keeps its update state in PostgreSQL and starts an update on the updater with a bearer token over the internal network updates. The updater fetches release.json and compose.yaml from github.com, attestations from api.github.com and images from ghcr.io. It reaches Docker only through docker-proxy on the internal network docker, as does the compose runner it starts to run Docker Compose with the install's folder read-only. docker-proxy reaches the Docker socket only through docker-filter, which checks what each call asks for. The updater writes the maintenance flag that Caddy reads to serve the updating page and the JSON 503s.
  feed[update.kaeso.app]:::outside
  github[GitHub]:::outside
  subgraph server [Your server]
    gateway[Gateway]:::accent
    postgres[(PostgreSQL)]
    updater[Updater]
    runner[Compose runner]
    folder[(Install's folder)]
    proxy[docker-proxy]
    socket[Docker socket]
    flag[(Maintenance flag)]
    caddy[Caddy]
  end
  feed -- releases --> gateway
  gateway --> postgres
  gateway -- starts an update --> updater
  github -- release files,<br>attestations, images --> updater
  updater -- network docker --> proxy -- only through docker-filter --> socket
  updater -- starts --> runner
  folder -- read-only --> runner
  runner -- network docker --> proxy
  updater --> flag
  flag -- updating page --> caddy
```

## The release feed

`update.kaeso.app` is a service run apart from this repository that reads the releases on GitHub. `v1/releases.json` lists the newest releases in the form of GitHub's releases API, always including the newest stable one. The service cuts notes at 64 KiB and keeps the whole file under 3 MiB, since the gateway reads at most 4 MiB. Each release's `release.json` is mirrored byte for byte under `download/v<version>/`, since the gateway takes a manifest only from its feed's own origin.

Each entry also carries `art`, the release's artwork, which update.kaeso.app chose once and keeps for good. It is a style, a palette and a seed that the UI library's `ReleaseArt` draws. Every new release is drawn in the `glow` style: its name in white on a dark ground, lit by one bloom of one of twelve lights, as the release articles on kaeso.app are. Earlier releases keep the flat geometric artwork they were given. A gateway that predates `glow` doesn't know it and keeps no artwork for such a release; once it is updated, its first check reads the list whole and keeps the artwork from then on. The gateway stores the first `art` it sees for a version in `update_releases.art` and never replaces it. `me/whats-new` returns it, and the console draws one from the version when a release has none.

Each answer from `v1/releases.json`, a `304` too, carries the `Kaeso-Stars` header with the number of stars logicplanes/kaeso has on GitHub. The gateway keeps the number from its last successful check in memory and returns it as `github_stars` in `instance/updates`. Without the header, as from a mirror, it is `null`. The console doesn't show it.

## The gateway

`services/updates.rs` and the `update_check` job look for releases. Every minute the job asks whether the next check is due (`update_settings.next_check_at`).

- **Listing.** A check fetches `releases_url?per_page=50` with `If-None-Match` and follows next-page links, at most ten pages, since a feed doesn't list releases in version order. It leaves out drafts, and pre-releases whose name ends in `(withdrawn)`, as `v1/releases.json` does. A changed list replaces `update_releases` in one transaction. The ETag counts only for the version that read the list (`update_settings.etag_version`): the first check of another version asks without it, so what an earlier version couldn't read, such as artwork in a newer style, is filled in.
- **Manifests.** For every release newer than the running version, the check fetches and stores its `release.json`, or the reason it couldn't. It fetches at most twelve per check, four at a time, newest first. A manifest comes only from `https://github.com/logicplanes/kaeso/releases/download/`, or from the origin of `updates.releases_url` for a mirror, and the client never follows a redirect from HTTPS to HTTP.
- **Timing.** The `update_check` job runs every minute, and the next check is 5 minutes later plus a random part of a minute, so installs don't ask in step. After a failure it is at least 15 minutes later, or later when the feed's `Retry-After` or GitHub's `x-ratelimit-reset` says so. It is never more than an hour later (`MAX_WAIT`), the longest GitHub's hourly rate limit asks for. Until then, `update_settings.blocked_until` holds the job's checks back. A check an instance admin starts through `instance/updates/check` waits for it at most a minute after the last check. That way a feed can't stop it, and calling it again can't hammer the feed. A wait an earlier version stored counts for an hour at most too. A job that panics counts as failed and runs again at its next turn.
- **Automatic updates.** With `update_settings.mode` at `automatic`, the default, the same job computes the update window with `kaeso_update::schedule`; at `manual` it starts nothing, and only `apply` installs a release. The window is the hour in the instance's IANA time zone, computed through `jiff` and its bundled time zone data, so daylight saving time moves it. Inside the window's hour, the job looks for releases when the last success is more than an hour old and the next check is due. It skips the plan's target when the last job to that version ended `rolled_back`, `rollback_failed` or `needs_attention`. Otherwise it starts the target like `apply`, with `update_jobs.automatic` set and no user, and claims the window in `update_settings.auto_window_at` in the same transaction, so one window starts at most one update. Until then, every run inside the hour tries again. Changing the mode or the window, or the time zone while updates are automatic, sets `auto_window_at` to now, so a change never starts an update at once.

`kaeso_update::policy::plan` chooses what to offer: the newest release on the channel that is newer than the running version. A release the feed marks as a pre-release counts as one, whatever its version. The offer is manual for a new major version, for `manual: true` in any crossed release's manifest, or when a manifest is missing. The target's `manual_since` counts too, so a crossed release the gateway never saw still makes it manual. The plan also needs the highest `updater_protocol` of the target and every crossed release, since a crossed release's changes to `compose.yaml` are in the target's too. An updater that speaks less, or less than the gateway's own protocol, is `outdated`, and the console shows the installer's command.

`update_jobs` holds every update, and a unique index allows one `running` row at a time. `apply` commits the row before it calls the updater:

- When the updater refuses (any answer but `202`) or can't be reached, the row ends `failed` at once, with `updater_refused` or `updater_unreachable`.
- When the request went out but no clear answer came back, the row stays `running` and the updater's own record decides.
- While a row runs, reading it asks the updater for its state and records the end once, usually from the new gateway after the switch.
- A job the updater still doesn't know two minutes after it started ends as `interrupted`. One the updater hasn't answered about for an hour ends as `updater_unreachable`.

## What a release carries

The Release workflow builds `kaeso-gateway`, `kaeso-console` and `kaeso-updater` and attests their build provenance. It then writes `release.json` (`scripts/release-manifest.mjs`), and a job that sees nothing but that file attests it. The same step writes the release's `compose.yaml`: `deploy/compose.yaml` with each Kaeso image pinned to the version and the digest of its index, such as `ghcr.io/logicplanes/kaeso-gateway:1.4.2@sha256:…`. `release.json` names that file's hash.

The release is created only when `release.json` and every image verify with `gh attestation verify` against this workflow on `refs/heads/prod` and the commit `release.json` names:

```json
{
  "schema": 1,
  "version": "1.4.2",
  "commit": "5388ad0b98aa3d957fea99e200259842bf746680",
  "manual": false,
  "manual_since": "1.3.0",
  "updater_protocol": 2,
  "images": {
    "gateway": {
      "name": "ghcr.io/logicplanes/kaeso-gateway",
      "digest": "sha256:…"
    },
    "console": {
      "name": "ghcr.io/logicplanes/kaeso-console",
      "digest": "sha256:…"
    },
    "updater": {
      "name": "ghcr.io/logicplanes/kaeso-updater",
      "digest": "sha256:…"
    }
  },
  "compose": { "name": "compose.yaml", "sha256": "…" },
  "migrations": {
    "postgres": "20261017140001_updates",
    "clickhouse": "0002_usage_rollups"
  },
  "runs_beside": "1.3.2"
}
```

| Field | Meaning |
| --- | --- |
| `commit` | The commit the Release workflow ran on, which the attestations name, not the release commit on top of it ([commits and attestations](../releasing.md#commits-and-attestations)) |
| `manual` | True when the workflow's **manual** input says so, or when the `docker-proxy` or `docker-filter` service, apart from its image and what it depends on, the `docker_filter` volume or the `docker` network differs from the previous release's, as the `yaml` package parses both files |
| `updater_protocol` | The updater protocol the release needs. It is 2 for every release since the updater applies `compose.yaml` and replaces itself |
| `manual_since` | The newest release up to this one with `manual: true`, carried over from the previous release's `release.json` |
| `migrations` | The latest PostgreSQL and ClickHouse migration of the release |
| `runs_beside` | The oldest release whose gateway [serves beside this one's](#gateways-side-by-side) on the databases this one has migrated. Left out when the last release's doesn't, or when nobody could tell. Updaters that don't know the field ignore it |

`kaeso_update::manifest` parses the file, refuses another schema, and checks every name, digest, migration, `manual_since`, `runs_beside` and the commit.

## The updater

`crates/kaeso-updater` is a small server on port 8081. `GET /healthz` needs no token; `GET /v1/status`, `POST /v1/updates` (`{ "id", "version" }`) and `GET /v1/updates/{id}` need `Authorization: Bearer` with the shared token. It runs one update at a time and keeps it in `/state/job.json`, written atomically after every change. An update runs these steps (`engine.rs`):

1. **Verifying.** It downloads `release.json` and verifies it before anything else, then checks the running install against it ([the checks](#what-the-updater-checks)). It keeps a copy of the local `compose.yaml` in `/state`. When that file with the new image versions and digests equals the release's byte for byte, the update switches containers. Otherwise it applies the release's file: it verifies the running release's `release.json`, checks its `compose.yaml` against it, and requires the local file to equal it, with or without the digests.
2. **Downloading.** It pulls the three images by digest, and each image's version label must equal the release. It verifies the running release's `release.json` the same way and compares the migrations. When they differ, or that manifest can't be had, the update counts as migrating the database. A pull may take as long as the images need, and ends when Docker reports no progress for 2 minutes. To apply a file, it then writes the new `compose.yaml` and runs the `pull` task.
3. **Switching.** It writes the maintenance flag. Then, for the console and then the gateway, it stops the container, renames it `…-previous`, and creates the new one from the old one's settings (`clone.rs`). Everything the old image brought is dropped, so the new image's environment, command and health check apply. To apply a file, the `stop` task stops every gateway and console container instead.
4. **Migrating.** It waits for each health check: 2 minutes for the console and 10 for the gateway's migrations, including a Docker call still waiting at the end. A crash, a restart or a stopped container fails at once. To apply a file, the `up` task starts the new configuration and waits up to 10 minutes for it.
5. **Online.** It writes the new versions and digests into `compose.yaml` when the file is still the one it checked, tags the images, removes the previous containers and clears the flag. After the update's end is saved, it starts the `replace` task and doesn't wait for it.

A failure before the switch changes nothing (`failed`), and puts the old `compose.yaml` back when the update had written the new one. A failure after it starts the previous containers again and waits for them (`rolled_back`, or `rollback_failed`). When the update applied a file, rolling back writes the old file back and runs `stop` and `up` with it.

When the new gateway may already have migrated the database, nothing is restored: the new gateway and console stay, and the update ends `needs_attention`. The same holds when the maintenance flag or a `…-previous` container can't be removed. When `compose.yaml` can't be written, or changed during the update, the update still ends `succeeded`, with `compose_unwritable` or `compose_changed` as its reason.

Every other Docker call has a limit of its own: 30 seconds to report the version, list, inspect, start or rename, the stop's grace period plus 15 seconds to stop, and 10 minutes to create, tag or remove.

On start, the updater waits up to two minutes for Docker. It then waits for every compose runner left from before to end, and removes it. It finishes an update that was `online`, finishes one whose new gateway turns healthy, and rolls back any other. An update that applied a file finishes when its `up` task ended well, runs `up` again when the new gateway may have migrated the database, and rolls back otherwise.

### Gateways side by side

The gateway's part of the switch differs when the release changes images only, its migrations are those of the running release or its `runs_beside` covers that one, and every gateway container can run twice: no published port, no fixed address, no network of the host or of another container (`clone.rs`). The record says so in `beside`.

1. The maintenance flag stays off, so Caddy goes on sending requests to the gateways. The console is switched as above.
2. The updater renames every running gateway to `…-previous`, then starts its successor under its name. Caddy finds both by the network alias `gateway` and takes the other one while a connection is refused.
3. Once every new gateway is healthy and `compose.yaml` is written, the updater stops the previous ones with `SIGUSR1`, which tells a gateway to [hand over](../../self-hosting/configuration.md#kaeso_shutdown_grace). The label `app.kaeso.hands-over` on the gateway's image says how many seconds that may take. A gateway without the label gets its usual signal and time. Meanwhile the step is `online`.

A new gateway that doesn't become healthy is removed, and the previous one, which never stopped, gets its name back. When the new one may have migrated the databases, it is stopped and stays, and the update ends `needs_attention`: the previous one serves on, but couldn't start again. After a restart in the middle, the updater finishes or rolls back as it does otherwise.

Jobs that must run once, such as reports, webhooks and cleanups, don't run in both: each takes a PostgreSQL advisory lock whose number is the same in every release (`crates/kaeso-server/src/jobs/mod.rs`).

The Release workflow finds `runs_beside` out (`scripts/side-by-side.mjs`). For each of the last three releases, newest first, it starts that release's own Compose package, uses it, and starts the new gateway beside the running one. Under steady requests, it then changes things through each gateway and looks for them at both: a key made and archived, a member invited and removed, what is logged, a guardrail, an alias, and a budget both share. A stream from before the migration has to end whole, no request may fail, and the project's usage has to have every request once. The first release that fails ends the search, and the run's summary says why. The job may fail without stopping the release.

Before the new gateway starts, it also opens the new console's pages in Chromium with the old gateway alone behind them (`scripts/side-by-side/pages.mjs`), as an update shows them until the new gateway is healthy. The summary names each page that breaks, and the run warns when one does with the last release's gateway. It doesn't change `runs_beside`: an update that stopped the old gateway for it would interrupt every request to spare people a page. [What a page has to stand](console.md#rules) is a rule of the console.

### Commands by hand

Docker Compose run by hand would replace the containers the updater is switching. So `kaeso update`, `up`, `down`, `restart` and `local remove` look before they change a local install (`crates/kaeso-cli/src/local/updater.rs`):

1. They read `/state/job.json` with `docker cp`, which works for every release and needs neither the gateway nor PostgreSQL, and look for a compose runner of that update, which replaces the updater after the record says that the update ended. While either works, they wait.
2. They stop the updater's container and read the record again. When an update began in between, they start the updater, which ends that update by itself, and wait again.
3. They do their work with the updater stopped. Compose starts every other service first and the updater last. After a failure, Ctrl+C or a signal, they start its container again.

When an update hasn't ended but its updater isn't running, they start the updater, which finishes the update or rolls it back, and wait for it. They set the update aside when that doesn't work, when the updater doesn't become healthy within two minutes, or when one step takes longer than an hour and a half: they stop the updater and its runner, mark the update as failed and `set_aside` in the record, and remove the maintenance flag. The mark tells the next start that the new gateway may have run, so it asks the databases before it starts an older release. If the update had written the new `compose.yaml` but not started its services yet, the old file goes back as well. Otherwise, the updater would go on with that update at its next start.

When `compose.yaml` names an older release than the running gateway, `kaeso up`, `kaeso restart` and the installer compare the last migrations in PostgreSQL and ClickHouse with those in the older release's `release.json`. Past them, they go on with the newer release. They do the same when a migration lies between the two that the databases don't show yet, since ClickHouse is migrated only after the gateway is healthy. They also do so when they can't find out, or when the updater's record names the newer release and says that `compose.yaml` was never written. Otherwise they start the older one (`crates/kaeso-cli/src/local/forward.rs`).

The installer does the same (`deploy/install.sh`). Before either starts the services, it clears away the containers an update that broke off left behind: Compose's new ones under their interim name, such as `499506a0bbcd_kaeso-console-1`, and the updater's `…-previous`. Both carry the service's labels, so Compose would take them for the service and fail. One whose service has another container under its proper name is removed; the only one of its service is renamed instead, since it may hold data in a volume without a name. It also stops a `docker-proxy` that is unhealthy or has lost `docker-filter`, so that one starts anew after `docker-filter`. No volume is touched.

### `docker compose up` during an update

Nothing of Kaeso runs in a plain `docker compose up`, so it can't wait. It reads the `compose.yaml` that is there and compares it with the service's containers:

| Step | What Compose does | What happens then |
| --- | --- | --- |
| **Verifying**, **Downloading** | Nothing, or it recreates containers after a change in `.env` | The updater reads a service's containers right before it stops them, so it switches the new ones. It stops when they run another release by then |
| **Switching**, **Migrating** | Keeps `…-previous`, which fits the file, and removes the new container. Up to Compose 5.5, it also starts the previous one. After a change in `.env`, neither fits, so it makes another one of the earlier release | The updater puts the new container back, up to three times |
| Applying a new file | Starts the new release beside the compose runner; one of the two fails on a container's name | The update ends `needs_attention`, `rollback_failed` or `failed`, and the installer or `kaeso up` repairs the install |

While a new container starts, the updater looks at every poll whether another container of the switched services runs, and stops it, so no earlier gateway works on a database that is being migrated for longer than that. It puts back what is missing before it goes `online`, once more after it has removed the `…-previous` containers, and also when it restarted in between. When the new gateway keeps being removed and may have migrated the database, the update ends `needs_attention`. Otherwise, the previous containers come back, or the ones Compose made in their place.

Compose can also take a new container away after the update has ended. A gateway that is told to stop finishes the PostgreSQL migrations or the requests it is running first, and Docker kills it only when its stop timeout of 75 seconds is over. By then, the update may have `succeeded`. So the updater keeps looking for 60 seconds longer than the stop timeout. When Docker has killed or removed a service's last container of the new release, or one of the earlier release has taken its place, the update goes back to `running` at `online`, and ends again once the container is back. Until then, Kaeso doesn't answer.

The updater usually has replaced itself by that time. The new one reads the record and goes on looking. It has no previous container left to copy, so it has Compose start the gateway and the console from the new `compose.yaml`.

What a person decides in that time stays:

- A service that was told to stop and ended by itself stays stopped.
- While another container of the service still runs, as after scaling the gateway down, nothing is added.
- A container that another command has created and not started yet is left to that command.
- The look ends when the updater itself is told to stop, which `docker compose stop` and `docker compose down` do before they stop the gateway, when `compose.yaml` names another release, and when the next update begins.

A container that somebody removes or kills by hand looks the same as one that Compose took away, so it comes back.

An update that was cut short can end before its gateway ran, as far as its record says. So `kaeso up` and the installer also take the release from the record when the update got as far as switching and the gateway that is left logs that a newer version migrated its database; the databases still decide.

A guard in `compose.yaml`, such as a service the gateway depends on that fails during an update, wouldn't help. Compose recreates and removes containers before it starts any, so the guard would run too late.

### The compose runner

Docker Compose can't run in the updater's own container: recreating the updater would end it. For a release that changes `compose.yaml`, and to replace itself, the updater creates a container through the proxy that runs `kaeso-updater compose <task>` from the release's verified updater image (`runner.rs`). The image carries a pinned, static Docker Compose binary.

- It runs as `0:0` with every capability dropped but `DAC_OVERRIDE`, so it reads the installing user's `.env` and `compose.override.yaml`, with `no-new-privileges`, a read-only root file system, 256 MiB and 128 processes.
- It mounts `KAESO_DIR` read-only at the same path and works there, so relative paths in `compose.yaml` resolve to the host paths the proxy checks. Like `docker compose` in that folder, it reads `.env`, but no variable exported only in your shell. The updater refuses to start one when `KAESO_DIR` isn't set or isn't the folder its own `compose.yaml` comes from (`install_unknown`).
- It joins only the `docker` network, with the alias `updater-runner` that the proxy's `-allowfrom` names, and reaches Docker at `tcp://docker-proxy:2375`. It sets no API version, so Compose agrees on the same one as `docker compose` run by hand, and the image labels it writes match.
- `guard.rs` refuses any other settings for it, and a label names its update.

The updater polls the runner until it exits, keeps the last lines of its log as the failure's detail and removes it. A runner that runs longer than its limit is removed and fails its task. The tasks run Docker Compose with explicit services (`compose_cli.rs`):

| Task | Runs | Services |
| --- | --- | --- |
| `pull` | `pull --quiet --policy missing` | Every service but `updater`, `updater-init`, `docker-proxy` and `docker-filter`; it refuses an image not pinned by digest, which the proxy wouldn't let Compose inspect, and a gateway setting the new gateway would refuse at startup (`gateway_settings.rs`), read from the resolved environment and the file `KAESO_CONFIG` names, since a migrating release can't roll back once its gateway has started. `up` leaves the settings alone, so a rollback starts the previous release |
| `stop` | `stop gateway console` | Every gateway replica and the console |
| `up` | `up --detach --wait --wait-timeout 600`, then `up --detach --no-deps --wait --wait-timeout 600` | The same as `pull` without `caddy` and `caddy-init`, then those two: Compose removes every container it replaces before it starts the first new one, so together with the others Caddy would be away until the new gateway has migrated |
| `replace` | `up --detach --no-deps --wait` | Every service with one of Kaeso's images but the gateway and console, such as the updater. `caddy` and `caddy-init` only when the release has another Caddy |

`replace` leaves the gateway and console out because they run already: an update that switched them created their containers itself, with the old configuration hash in their labels, so a later `docker compose up -d --wait` in the install's folder recreates them once. Containers that another version of Docker Compose created can carry a different configuration hash too, so the first `up` may recreate services whose definition didn't change.

`replace` compares Caddy by the label `app.kaeso.caddy` of the console's image: a checksum of Caddy, its base image and the configuration of `kaeso-edge` (`scripts/caddy-sources.mjs`). Alpine's packages have no fixed version, so a newer set of certificates alone doesn't change it. When the running container has the same label as the new image, Caddy runs on with the earlier release's image. When a label is missing or Caddy isn't healthy, it is replaced. The next `docker compose up -d --wait` by hand moves it to the image `compose.yaml` names.

The updater reaches Docker only at `http://docker-proxy:2375/`, whose allow-list in `compose.yaml` names every path it and the runner use, for any API version from 1.44 on:

- `HEAD` reaches `/_ping`.
- `GET` reaches the version, the container list, a container by its short or full id, a container's log by its full id, an image by id or by a name pinned to a digest, and the networks and volumes, as lists or by name.
- `POST` reaches `images/create`, the tag of a Kaeso image by digest, `containers/create`, the start, stop and rename of a container by its full id, and `networks/create` and `volumes/create`.
- `PUT` reaches a container's `archive` by its full id, which Compose uses to copy `configs` into a container.
- `DELETE` removes a container by its full id.

The proxy also allows bind mounts only from `KAESO_DIR`, the install's folder that `.env` names, and refuses `VolumesFrom`. Without `KAESO_DIR` it refuses to start, because an empty value would allow every bind mount.

The proxy reaches Docker only through `docker-filter`, which runs the updater image as `kaeso-updater docker-filter` (`docker_filter.rs`). It alone mounts the Docker socket, has no network, and serves the proxy a socket in the `docker_filter` volume. It reads what the proxy can't, the body and the query of each call, and applies the limits in `guard.rs`, whoever sends the call:

- A new container must name its image by digest, and an image of `ghcr.io/logicplanes` must be one of Kaeso's three. It must not be privileged, add a capability beyond Docker's default set, map devices, or share the PID, IPC, UTS or network namespace of the host or another container.
- It must not loosen `SecurityOpt`, `MaskedPaths` or `ReadonlyPaths`, take volumes from another container, or choose a runtime, volume driver or cgroup parent. A field that Docker reads outside `HostConfig`, or that the filter doesn't know, must be empty.
- Bind mounts must come from `KAESO_DIR`, only its `compose.yaml` may be writable, and a read-only one must be read-only all the way down. A volume mount takes no driver options and no subpath.
- A container that joins as `updater-runner`, by name or alias, must pass the compose runner's own checks.
- A pull must name its image by digest, and a tag gives a Kaeso image pulled by digest a version under its own name.
- `networks/create` takes the bridge driver without options, and no range but the `edge` network's, `EDGE_SUBNET`: Docker checks a chosen range against no route of the host, so a network over the server's own range would take its traffic. `volumes/create` takes the local driver without options.
- A container joins only the install's networks, or a network the install joins but doesn't own, such as one made by hand for a reverse proxy, beside the install's containers there. On such a network it needs a name of the install's, `<project>-…`, and takes only the aliases, addresses and other settings the install's containers have there, since Docker resolves a container's name and aliases on every network it joins. A rename keeps a container on such a network under a name of the install's.
- Inspecting, reading logs, starting, stopping, renaming and removing reach only the install's containers and its compose runners, never another stack's: their environment holds that stack's secrets.
- `PUT archive` copies only into a container that isn't running, and a start waits until the copy is done.
- Every other call is refused, and so is a body Docker could read differently: a field name in another case, twice, or outside ASCII.

A refused call gets a `403` in Docker's error format, and the filter logs it. Inspecting a container of the install still shows its environment, so the updater can read the install's passwords. That is why the updater stays opt-in. A release that changes `compose.yaml` can configure the install as it likes within the filter's limits, so the release's signature is what an apply trusts.

`docker-proxy` and `docker-filter` can't be recreated through the proxy, so `scripts/release-manifest.mjs` marks a release manual when either service, the `docker_filter` volume or the `docker` network changes. A new tag of the updater image alone doesn't count, nor does the order the two start in, which is no part of a container. So `docker-filter` keeps the version the installer last started.

`guard.rs` checks every body before it goes out. A new container must take its name, and every `HostConfig` field that can widen a container, from the one it replaces. These fields cover:

- Privileges and capabilities
- Devices, namespaces and the network
- Mounts, `ReadonlyRootfs`, `Tmpfs`, `MaskedPaths` and `ReadonlyPaths`
- Published ports and name resolution (`ExtraHosts`, `Dns`, `Links`)
- `GroupAdd` and `CgroupParent`
- The limits (`Memory`, `PidsLimit`, `Ulimits`)
- `Init` and `LogConfig`

A pull must name a Kaeso image by digest, and a compose runner must take exactly the settings above. These checks catch a mistake in the updater; `docker-filter` holds the limits above even against someone who controls it.

### What the updater checks

`verify.rs` refuses the update unless all of these hold:

- The updater speaks the release's `updater_protocol`.
- For a release that changes `compose.yaml`, the local file is the running release's own, whose hash its verified `release.json` names, and `KAESO_DIR` is the folder it comes from.
- It finds the gateway and console containers of its own Compose project, from its own container's labels, and no `…-previous` container is left from an earlier update.
- The running version, from the gateway image's `org.opencontainers.image.version`, is older than the release, and the release is not a new major version.
- Neither `manual` nor `manual_since` asks for steps by hand after the running version.
- Once `crates/kaeso-update/data/release-keys.txt` lists keys, `release.json.sig` from the release holds a valid signature of every listed key over `release.json`'s bytes, such as Ed25519 and ML-DSA-87 under one key id ([signing releases](../releasing.md#signing-releases)). GitHub's attestations are signed with classical keys, so this is what still holds against a quantum computer. While the list is empty, no signature file is needed.
- Every attestation, listed by `api.github.com/repos/logicplanes/kaeso/attestations/sha256:…` and fetched from the address the list gives (`source.rs`), is a Sigstore bundle that [sigstore-rs](https://github.com/sigstore/sigstore-rs) verifies against the trust root in `data/trusted_root.json`. That covers the certificate chain to Fulcio, the SCT, the DSSE signature and the transparency log entry.
- The certificate names `https://github.com/logicplanes/kaeso/.github/workflows/release.yml@refs/heads/prod`, issued by `https://token.actions.githubusercontent.com`.
- The log's signed entry timestamp verifies with the Rekor key, which the updater checks itself. A bundle without one, as Rekor v2 writes them, is refused with a message that says so.
- Every Fulcio authority, CT log and Rekor key is used only within its `validFor` in the trust root, at the entry's integrated time.
- The in-toto statement is SLSA provenance v1 for the subject's name and digest, from the workflow and the commit `release.json` names. For an image, the subject is its index, fetched from `ghcr.io` by digest.

## The edge

Caddy reads the maintenance flag from the `maintenance` volume. While it exists, every request gets the maintenance answer at once; otherwise a `502`, `503` or `504` from the gateway or the console does.

`/kaeso-maintenance.json` serves the flag, such as `{"state":"updating","step":"migrating"}`, so the page can name the step. The page is inline in `compose.yaml`, with a content security policy that allows its own style and script by hash. `crates/kaeso-server/tests/server/edge.rs` checks that the JSON answers match what `ApiError` and `kaeso_codecs::dispatch::encode_error` produce, and that the hashes match.

## Tests

| Where | What |
| --- | --- |
| `crates/kaeso-update` | Version tags, channels, the plan with majors, manual steps, pre-releases and the protocol it needs, the manifest and the protocol |
| `crates/kaeso-server/tests/server/updates.rs` | The gateway against a mock GitHub and a mock updater: conditional requests, backoff and its one-hour cap, manifests, rights, the audit log, the one-update lock and every ending |
| `crates/kaeso-updater/tests/verify.rs` | The real attestations of Kaeso 0.1.0 verify; another image, commit, workflow, signature or log entry doesn't |
| `crates/kaeso-updater/src/guard.rs` | Containers that differ from the replaced one in a widening `HostConfig` field, other names and other images are refused, and so is a compose runner with wider settings |
| `crates/kaeso-updater/tests/docker_filter.rs` | The filter against a fake Docker API: every call an update makes passes unchanged, each wider container, pull, network, volume and copy is refused before Docker sees it, and logs stream through |
| `crates/kaeso-updater/src/compose_cli.rs` | Every task's Docker Compose command against a fake binary, and unpinned images refused |
| `crates/kaeso-updater/tests/compose_cli.rs` | Which services the last step replaces: Caddy only when another one runs, or one that can't be compared |
| `crates/kaeso-updater/tests/engine.rs`, `server.rs` | The updater against a fake Docker API with fake compose runners: a full update, an applied `compose.yaml`, every refusal, rollbacks, runners that never end, restarts at every step, the self-replacement, the state file and the API |
| `crates/kaeso-updater/tests/beside.rs` | The switch with two gateways side by side: when the old one hands over, how long it has, a new one that fails, replicas and restarts in the middle |
| `scripts/release-manifest.test.mjs` | The manifest, the pinned `compose.yaml`, a changed `docker-proxy` or `docker-filter`, `manual_since`, the latest migrations and the commit |
| `scripts/side-by-side.test.mjs` | Which release `runs_beside` names after some failed, and that the pages it opens are the console's; the script itself needs Docker and runs in the Release workflow |
| `scripts/caddy-sources.test.mjs` | Caddy's checksum changes with its sources and its system, and stays when only the console changes |
| `e2e/install` | The install with the updater profile, the proxy and its allow-list, a compose runner applying a changed `compose.yaml` through it and refusing gateway settings the release refuses, a bind mount outside the install refused, a container wider than Kaeso's services and a network over another range refused by `docker-filter`, the console replaced on a network it shares with a proxy while names and networks the install doesn't have there are refused, and Caddy's answers in every format while Kaeso is away |
| `apps/console` | The Updates page in every state, and the updating page in three languages |

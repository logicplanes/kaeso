---
title: Upgrades
description: Choose whether Kaeso installs new releases by itself or when you say, update by hand, and know what happens while it updates.
order: 11
---

Keep your install on the newest release. With the [updater](#the-updater), which the installer turns on, new releases install by themselves in the [update window](#the-update-window), or only when you press **Update now** if you [choose manual updates](#choose-how-updates-install). You update by hand only when a release waits for you. Every release gives all parts of Kaeso one version number and follows semantic versioning, and its `compose.yaml` pins every image to a version and a digest.

## New releases

The gateway looks for new releases at `update.kaeso.app` every 5 minutes, and 15 minutes later after a failure. When the feed asks it to wait longer, it waits an hour at most. The request carries nothing about your install, not even its version: it says only `User-Agent: kaeso-gateway`. An unchanged list costs only a short `304` answer. Once an instance admin agrees, a check is followed once a day by the anonymous [usage report](usage-report.md). After a check, the gateway also asks for [announcements from Kaeso](announcements.md), in a request that says as little, unless they are turned off.

Instance admins see the result under **Settings** › **Instance** › **Updates**. The page leads with the running version, whether it is up to date and when the gateway last looked. When a release is out, it shows what the release brings and when it installs, with the notes of every release since. **Check now** looks at once, and **Update now** installs the newest release the updater can take, in either mode.

**Check now** and the Platform API's `instance/updates/check` look at once, even when checks are off or the feed asked the gateway to wait. They ask the feed at most once a minute. Instance admins get an email about each new release, with when it installs, unless they turned it off ([choose your emails](../console/account.md#choose-your-emails)). A **New** mark beside **Updates** shows a release that waits for you: every new release while updates are manual, and a new major version in either mode. Kaeso shows no banners about releases.

| Setting | Default | What it does |
| --- | --- | --- |
| **Pre-releases too** | Off | Also offers release candidates. An install that runs a pre-release is offered the stable release that follows it. |
| **How updates install** | **Automatically** | **Manually** installs nothing until an instance admin presses **Update now** ([choose how updates install](#choose-how-updates-install)). |
| **Update window** | **Every day** at 03:00 | When new releases install by themselves, while updates install automatically ([the update window](#the-update-window)). |

On a new install, **Pre-releases too** and **How updates install** start from `KAESO_UPDATES_CHANNEL` and `KAESO_UPDATES_MODE` ([configuration](configuration.md#updates)). After that, instance admins change the settings on the page, and the instance audit log records each change. Only `KAESO_UPDATES_CHECK` stops the gateway from looking, for installs without internet access.

To watch installs from Prometheus, `/metrics` has `kaeso_update_available` ([metrics](monitoring.md#metrics)): 1 with the newer release as `version` while one is offered on the install's channel, 0 with the running version while the install is up to date, and no series while `KAESO_UPDATES_CHECK` is off. Alert on `kaeso_update_available == 1`. Only the gateway that runs the check refreshes it after a check, so with several gateways use `max()` across them.

### Installs without internet access

Turn off the gateway's outgoing checks in `compose.override.yaml` before the first start:

```yaml title="compose.override.yaml"
services:
  gateway:
    environment:
      KAESO_UPDATES_CHECK: "false"
      KAESO_KPMR_SYNC: "false"
```

The gateway then uses the model data built into the release, the **Updates** page shows the running version, and you update by hand. If you keep a mirror that answers like `update.kaeso.app` or GitHub's releases API, point `KAESO_UPDATES_RELEASES_URL` at it instead, and a mirror of the KPMR catalogue goes into `KAESO_KPMR_URL` ([KPMR](../kpmr/sync.md#without-internet-access)).

## The updater

The updater is an optional service in `compose.yaml`, with its own Docker socket proxy. It is the only part of Kaeso that talks to Docker, and what installs new releases, by themselves or with **Update now**. The installer turns it on, and an install by hand turns it on in `.env`.

### Turn on the updater

The updater needs Docker Engine 25 or newer. The installer turns it on unless you pass `--no-updater`, and later runs keep that choice. To turn it on for an install that runs without it, run the installer again in the install's folder with `--updater`:

```bash
curl -fsSL https://kaeso.app/install.sh | sh -s -- --updater
```

To turn it off, run the installer with `--no-updater` instead. It removes the updater's containers, and Kaeso then updates only [by hand](#update-by-hand).

To turn it on by hand instead:

1. In the install's folder, give the gateway and the updater a shared token, turn on the `updater` profile and name the install's folder:

```bash
echo "KAESO_UPDATER_TOKEN=$(openssl rand -hex 32)" >> .env
echo "COMPOSE_PROFILES=updater" >> .env
echo "KAESO_DIR=$PWD" >> .env
docker compose up -d --wait
```

2. New releases now install by themselves in the [update window](#the-update-window), or with **Update now** while updates are manual. **Settings** › **Instance** › **Updates** shows when the next window opens.

The page says when the updater isn't installed, doesn't answer, or is too old for a release. When Docker's socket isn't at `/var/run/docker.sock`, as with rootless Docker, set `DOCKER_SOCKET` in `.env`. When `docker-proxy` doesn't start and its log asks you to set `KAESO_DIR`, add it as in step 1.

To keep the token out of `.env`, put it in a file and give it to both services as a [Compose secret](https://docs.docker.com/compose/how-tos/use-secrets/). Both read `KAESO_UPDATER_TOKEN_FILE`:

```yaml title="compose.override.yaml"
services:
  gateway:
    environment:
      KAESO_UPDATER_TOKEN_FILE: /run/secrets/updater_token
    secrets: [updater_token]
  updater:
    environment:
      KAESO_UPDATER_TOKEN_FILE: /run/secrets/updater_token
    secrets: [updater_token]
secrets:
  updater_token:
    file: ./updater-token
```

### Which releases the updater installs

The updater installs a release, in the update window or with **Update now**, when all of these hold. Otherwise, the release waits for you: the console shows its notes and the installer's command that updates to it.

- It isn't a new major version. A migration that needs a manual step always makes a major version, so a major version waits for you to read its notes.
- No release on the way asks for steps by hand. A release does when it changes `docker-proxy`, `docker-filter` or their network, or when the maintainers mark it so.
- It carries `release.json`, the signed manifest the updater reads.
- The updater is new enough for it. When it isn't, the installer's command updates it once.

> [!NOTE]
> Installs from before {{version}} whose console asks for the installer have an updater too old for newer releases. Run the installer once in the install's folder; after that, the updater installs new releases again:

```bash
curl -fsSL https://kaeso.app/install.sh | sh -s -- --update --version {{version}}
```

Most releases change only the image versions in `compose.yaml`. A release that changes more, such as a new setting or service, installs the same way when two more things hold:

- The install's `compose.yaml` is the running release's own. Keep your changes in `compose.override.yaml`.
- Every image in `compose.override.yaml` is pinned by digest, such as `postgres:18.6-alpine@sha256:…`.

### Choose how updates install

Under **Settings** › **Instance** › **Updates**, **How updates install** chooses one of two modes:

- **Automatically**, the default: new releases install by themselves in the [update window](#the-update-window).
- **Manually**: nothing installs until an instance admin presses **Update now**. A **New** mark beside **Updates** shows each new release, and the email about it says to install it from the page.

**Update now** works in both modes. It asks you to confirm; when your last sign-in isn't recent, Kaeso asks you to sign in again first. The page then follows each step [until Kaeso is back](#how-an-update-runs).

Choosing **Automatically**, and changing **Pre-releases too**, the update window or the install's time zone while it is on, needs `instance.updates.apply` and a sign-in within the last 15 minutes. Choosing **Manually**, and changing the settings while it is on, needs only `instance.updates.manage` ([rights](../concepts/rights.md)). On a new install, the mode starts from `KAESO_UPDATES_MODE`.

### The update window

While updates install automatically, new releases install in the update window: **Every day** or on one day of the week, at an hour; it starts as **Every day** at 03:00. Change it under **Settings** › **Instance** › **Updates** with a sign-in within the last 15 minutes. The hour is in the install's time zone, set under **General**, daylight saving time included. The window stays open for an hour, and while a release waits for it, the page says when that release installs.

In the window, the gateway looks for releases if it hasn't in the last hour. It then updates to the newest release the updater installs. A new major version or a release with steps by hand waits for you. So does a release whose last update ended **Rolled back**, **Rollback failed** or **Needs attention**: the window skips it and installs the next release.

Until an update starts, the gateway tries again every minute while the window is open, so a release list that can't be fetched or an updater that isn't ready only delays it. A window that closes without an update passes, as does one the gateway doesn't run through, and the next one counts. The history and the audit log record each automatic update without a person.

To install a release outside the window, such as a skipped one after you've found the cause, press **Update now**, or call the Platform API's `POST /platform/v1/instance/updates/apply` from a script. It needs `instance.updates.apply` and a recent sign-in ([rights](../concepts/rights.md)), and takes the newest release the updater installs.

### How an update runs

An update takes about a minute, and up to 10 minutes longer when the old gateway still has open requests to finish. **Settings** › **Instance** › **Updates** follows each step while it runs, also after you left the page and came back:

1. **Check the signatures.** The updater checks that the release and every image were built by Kaeso's Release workflow. When any check fails, nothing is installed and Kaeso keeps running. GitHub answers 60 requests an hour from one address, and the check takes about five. When other programs behind the same address have used them up, the update ends **Not installed** and says when GitHub answers again; update after that. An automatic update tries again in its next window.
2. **Download the images.** It pulls the new gateway, console and updater images. When the release changes `compose.yaml`, it writes the new file and keeps the old one. It then checks that the new gateway takes the install's settings, in `.env`, `compose.override.yaml` and the file `KAESO_CONFIG` names, and has Docker Compose pull the release's other images. When the new gateway would refuse a setting at startup, or the updater can't read that file from the install's folder, the update stops here with the reason, puts the old `compose.yaml` back and ends **Not installed**.
3. **Switch to the new version.** It replaces the console, then the gateway, with containers from the new images, keeping their settings. When the release changes `compose.yaml`, Docker Compose stops both and then starts every service of the new file instead, Caddy last. Until then, Caddy answers in their place ([while Kaeso updates](#while-kaeso-updates)).
4. **Migrate the database.** The new gateway migrates the databases as it starts. The updater gives it up to 10 minutes to become healthy.
5. **Back online.** The updater writes the new versions into `compose.yaml`, so a later `docker compose up -d --wait` starts the same images.

Requests go on all the time during most updates. The new gateway starts beside the old one. Once it is healthy, the old one takes no new requests and finishes the open ones, streams and Realtime sessions included, for up to 10 minutes; the page says so meanwhile. If the new gateway doesn't start, the old one has never stopped. Only the console is away for a few seconds.

The old gateway stops first when the release changes `compose.yaml` or migrates the databases to a form your version can't work with, and when the gateway publishes a port on the server or has a fixed address. Each release is tried beside the three before it, so an update from an older version that migrates the databases stops the old gateway too. Its open requests have 30 seconds, and Caddy answers until the new one runs.

Once the update has succeeded, the updater replaces itself and every other service that runs one of Kaeso's images. Replacing Caddy closes Kaeso's ports for some seconds and breaks off the streams that are open, so the updater leaves it running when the release neither has another Caddy nor changes `compose.yaml`. Caddy then runs on with the earlier release's image until the next `docker compose up -d --wait` or `kaeso up`, or until a release changes it. The new updater reports how the update ended. Only one update runs at a time, and the instance audit log records each one.

[Updates](../development/architecture/updates.md) explains how the updater verifies a release and switches containers.

### Docker Compose by hand while an update runs

Don't run `docker compose up` in the install's folder while an update runs. Docker Compose doesn't know of the update and undoes parts of it. To start Kaeso, run the installer again, or `kaeso up` for a [local install](../cli/local.md): both wait for the updater.

If it happened, the updater puts its new containers back, up to three times, and the update goes on. Docker may take the new gateway away more than a minute later, when the update has already ended. The updater looks out for that for a good two minutes and starts it again; until it runs, Kaeso doesn't answer. If you stop Kaeso in that time, it stays stopped, but a container that you remove or kill by hand comes back. When Kaeso isn't whole afterwards, run the installer again, or `kaeso up`. Either one clears away the containers that were left and starts what is missing. When the new release has changed the databases already, it goes on with that release. The data stays.

### Results

Each update ends with one of five results, depending on where it stops:

```mermaid
flowchart TD
  accTitle: How an update ends
  accDescr: The updater checks the signatures and downloads the images. A failure there ends Not installed and changes nothing. It then switches the containers, and the new gateway migrates the databases. If it comes back online, the update ends Updated. If it fails, the updater starts the previous version again and ends Rolled back, or Rollback failed when that doesn't start. When the new gateway may already have migrated the databases, the update ends Needs attention instead.
  before[Check the signatures,<br>then download]
  after[Switch the containers,<br>migrate, back online]
  before --> after --> updated[Updated]:::accent
  before -. fails, nothing changed .-> notinstalled([Not installed])
  after -. fails .-> migrated[May the new gateway have<br>migrated the databases?]
  migrated -. yes .-> attention([Needs attention])
  migrated -. no .-> restore[Start the previous<br>version again]
  restore --> rolled([Rolled back])
  restore -. fails .-> rfailed([Rollback failed])
```

The page's history shows how each update ended:

| Result | Meaning |
| --- | --- |
| **Updated** | The new version runs. If the result says the updater couldn't write `compose.yaml`, download the new release's `compose.yaml` over it as in [update by hand](#update-by-hand). |
| **Not installed** | Nothing changed. |
| **Rolled back** | The new version didn't start, and the previous one runs again. |
| **Rollback failed** | The new version didn't start, and neither did the previous one. |
| **Needs attention** | Someone has to look. The detail says what happened and what to do. |

The updater rolls back on its own whenever it safely can, and puts the previous `compose.yaml` back when the release changed it. It can't roll back when the new gateway fails after it may have migrated the databases, because the previous gateway can't start against them. Then it ends with **Needs attention** and leaves the new gateway and console in place. It keeps the previous ones stopped as `kaeso-gateway-1-previous` and `kaeso-console-1-previous`; when the two gateways ran side by side, it stops the new gateway, and the previous one goes on serving under that name until it restarts, or, for a release that changed `compose.yaml`, keeps the new file. Choose one way forward:

- Find out why the new gateway doesn't start with `docker compose logs gateway`, fix it, and download the new release's `compose.yaml` as in [update by hand](#update-by-hand).
- Or restore the backup and run the old version, as in [downgrade](#downgrade).

Then remove any `…-previous` container with `docker rm`, or run the installer again, which clears away the containers an update left behind and starts what is missing, with the new release when that one changed the databases already. The updater starts no other update while one exists.

### What the updater may do

The updater can create containers, so it needs Docker, which is close to root on the server. Two services stand between it and Docker's socket. `docker-proxy` checks the method and path of each call and where bind mounts come from. `docker-filter`, which alone mounts the socket, checks what each call asks for. Whoever controls `docker-filter` controls the server. The updater is built to keep its own power narrow:

- It answers only the gateway, on an internal network, and only with the shared token. The gateway passes it a version number and nothing else.
- It reaches Docker only through `docker-proxy`, which lets through only the calls an update and Docker Compose need. It allows bind mounts only from `KAESO_DIR`, the install's folder, so change `KAESO_DIR` when you move the folder.
- Behind the proxy, `docker-filter` refuses a container that is privileged, adds a capability beyond Docker's default set, maps a device or shares a namespace with the host. It also refuses a writable mount of anything in the install's folder but `compose.yaml`, a pull not pinned by digest, and a copy into a running container. It starts a container or copies files into one only when it could have created that container itself. A new container joins only the install's own networks, or a network you made by hand beside the install's containers there and under their names, and mounts only its own named volumes, never one with driver options or the one that holds the filter's socket. It inspects, starts, stops and removes only the install's containers, never another stack's. On a host whose Docker uses a runtime other than runc or crun by default, update with the installer. These limits hold even when the updater or its runner doesn't.
- For a release with images alone, it replaces only the gateway and console containers of its own Compose project, with images it verified. It refuses to create a container whose privileges, capabilities, devices, namespaces, network, mounts, ports, name resolution, groups or limits differ from the one it replaces.
- For a release that changes `compose.yaml`, it runs Docker Compose in a short-lived container from the release's verified updater image. That container runs as root with one capability, passing file permission checks, which reading `.env` and `compose.override.yaml` needs. It has a read-only file system and the install's folder mounted read-only, and reaches nothing but `docker-proxy`. Docker Compose then does what `docker compose up -d --wait` would: it creates, recreates and removes the install's services, creates their networks and volumes, and copies configuration files into containers.
- It writes only a `compose.yaml` whose hash the release's signed `release.json` names, and only over a file that is the running release's own or differs from it in the image versions alone.
- Unless old and new gateways can run side by side, every one stops before any new one starts, [several gateways](scaling.md) too, so no old gateway runs against a database the new one is migrating.
- It replaces itself only after an update succeeded, and never recreates `docker-proxy` or `docker-filter`: a release that changes them asks for steps by hand. Until then, `docker-filter` keeps the version the installer started.

The updater can read the settings of the install's containers, including the database passwords in their environment, but no other stack's. A release that changes `compose.yaml` can set any part of the install's configuration within the limits of `docker-filter`. That is what you trust when you trust a release signed by Kaeso's Release workflow. A service of your own in `compose.override.yaml` stays within the same limits when the updater applies it; update an install whose services need more with the installer. Without the `updater` profile, nothing in Kaeso has Docker access.

## Update by hand

Update by hand for a new major version, a release with steps by hand, or an install without the updater. On Kubernetes, the Helm chart updates with `helm upgrade` instead ([Kubernetes](platforms/kubernetes.md#upgrade)).

1. Read the release notes for anything that needs action. They are on the [releases page](https://github.com/logicplanes/kaeso/releases) and under **Settings** › **Instance** › **Updates**. With a reverse proxy of your own, check that it sends every path the gateway serves, as [your own reverse proxy](domains-and-tls.md#use-your-own-reverse-proxy) lists them; a release that adds a path, such as `/v1beta/` and `/v2/`, names it in its notes.
2. [Back up](backups.md) PostgreSQL, and ClickHouse while it keeps request logs, so you can [go back](#downgrade) if you need to.
3. In the install's folder, run the installer with `--update` and the release you update to. It downloads that release's `compose.yaml` and `release.json`, and replaces the install's `compose.yaml` only when its hash matches the one `release.json` names. It keeps the old file as `compose.yaml.previous`, never goes back to an older release, and then pulls the images and starts them. Without `--version`, it installs the newest stable release. While the updater installs a release, the installer waits until it is done, and the updater stands still while the installer works.

```bash
curl -fsSL https://kaeso.app/install.sh | sh -s -- --update --version {{version}}
```

4. To also check the signature of Kaeso's Release workflow yourself, use these commands instead of the installer. Set `version` to the release you update to, then download, check and start it. The commands download `compose.yaml` and `release.json` into a temporary folder and check them, with the [GitHub CLI](https://cli.github.com) signed in and `jq`:
   - the signature of Kaeso's Release workflow on `release.json`;
   - the hash of `compose.yaml` that `release.json` names, and with it the digest of each Kaeso image;
   - the version `release.json` names.

   Only then do they move both files into the install's folder, pull the images, stop the updater and start everything. They don't wait for the updater as the installer does, so check under **Settings** › **Instance** › **Updates** first that no update is running. `.env`, `master-keys` and `compose.override.yaml` stay as they are.

```bash
version={{version}}
(
  set -euo pipefail
  dir="$(mktemp -d)"
  url="https://github.com/logicplanes/kaeso/releases/download/v$version"
  curl -fsSL -o "$dir/compose.yaml" "$url/compose.yaml"
  curl -fsSL -o "$dir/release.json" "$url/release.json"
  gh attestation verify "$dir/release.json" --repo logicplanes/kaeso \
    --signer-workflow logicplanes/kaeso/.github/workflows/release.yml \
    --source-ref refs/heads/prod
  sum="$(jq -r .compose.sha256 "$dir/release.json")"
  echo "$sum  $dir/compose.yaml" | sha256sum -c -
  jq -e --arg version "$version" '.version == $version' "$dir/release.json"
  mv "$dir/compose.yaml" "$dir/release.json" .
  rmdir "$dir"
  docker compose pull
  docker compose --profile updater stop updater
  docker compose up -d --wait
)
```

The commands stop at the first one that fails and leave the install as it was. Docker checks every image it pulls against the digest in `compose.yaml`. The last command returns once the new gateway and console are healthy, and fails if one isn't.

With the `compose.yaml` of an older release, the last command can end with `dependency docker-proxy failed to start` when a request ran for longer than half a minute meanwhile. Kaeso itself runs on the new release then, and only the updater hasn't started. Run `docker compose up -d --wait` once more.

The gateway migrates the databases when it starts. Migrations only move forward and run in order, so you can skip versions.

When the updater can't install a release, the console shows the installer's command with the exact version.

## While Kaeso updates

While the updater switches versions, or whenever the gateway or the console doesn't answer, Caddy answers in their place:

| Request | Answer |
| --- | --- |
| A console page | 503 with a page in the browser's language that says what is happening, checks every 5 seconds and returns when Kaeso is back |
| `/platform/v1/*`, `/mcp`, `/mcp/*`, `/oauth/*`, `/ingest/*` and `/.well-known/oauth-*` | 503 with the Platform API's error, type `unavailable` |
| `/v1/messages`, and other `/v1/*` with an `anthropic-version` header, except `/v1/chat/completions`, `/v1/responses`, `/v1/responses/*`, `/v1/embeddings`, `/v1/decisions` and `/v1/systemone` | 529 with Anthropic's `overloaded_error` |
| `/v1beta` and `/v1beta/*`, Gemini's methods under `/v1/models/*`, and `/v1/models`, `/v1/models/*` and `/v1/decisions` with an `x-goog-api-key` header or a `key` query parameter and no `Authorization` header | 503 with Gemini's `UNAVAILABLE` error |
| `/v1/systemone` | 529 with System One's `detail` |
| `/v2` and `/v2/*`, and other requests with an `xi-api-key` header | 503 with ElevenLabs' `service_unavailable` error |
| Other `/v1/*` | 503 with OpenAI's `service_unavailable_error` |

Every answer carries `Retry-After: 30`, which the OpenAI and Anthropic SDKs honour when they retry.

## Downgrade

Migrations can't be undone. A gateway refuses to start against a PostgreSQL database that a newer release migrated, and says so. Against a ClickHouse database a newer release migrated, it starts but writes no request logs, and logs `ClickHouse migrations failed; request logs are not written`.

To go back to an older release:

1. Restore the PostgreSQL backup taken before the upgrade into an empty database, as in [restore PostgreSQL](backups.md#restore-postgresql), and leave the gateway stopped. Everything since that backup is lost ([what a restore changes](backups.md#what-a-restore-changes)).
2. If the newer release migrated ClickHouse, [set ClickHouse back](backups.md#set-clickhouse-back) too.
3. Download the older release's `compose.yaml` and start it with `docker compose up -d --wait`.
4. [Choose **Manually**](#choose-how-updates-install) once the older release runs. With automatic updates, which the restored settings may have on again, the next update window installs the newest release.

Without a migration between the two releases, steps 3 and 4 alone are enough. The installer and `kaeso up` ask the databases when they find an older `compose.yaml` beside a newer gateway. They start the older release when its data still fits, and otherwise go on with the newer one.

Settings the older release doesn't know have to go first, because it doesn't start with an unknown one in its [configuration file](configuration.md#how-the-gateway-reads-settings). From 0.11.2 to 0.11.1, remove `idle_timeout` there and, in the console, every **Audio cache read price** a project has set: 0.11.1 can't load that project's models with one.

Releases after 0.11.2 leave out a field a newer one stored that they don't know, and keep it when someone edits the rest, so it applies again after the next upgrade. An alias whose route has a rule or a step they don't know refuses requests until then, also when it has a model's name, and the models it uses can't be removed. Releases after 0.11.4 list it in the console as **Needs a newer Kaeso**, where you can delete it. A project whose guardrail has a detector they don't know refuses requests too, since neither can be applied in part. A provisioned key that asks for more than they know can't be claimed, and an eval with such a scorer waits.

## Upgrading to 0.9.0

With the updater on, install this release by hand once. It adds `docker-filter`, which the updater never recreates ([what the updater may do](#what-the-updater-may-do)), so the updater waits and the console shows the installer's command. Run it in the install's folder:

```bash
curl -fsSL https://kaeso.app/install.sh | sh -s -- --update --version 0.9.0
```

To go straight to a newer release, name that one instead. Then read what changed in every release in between, on this page and in its notes.

- **What changes.** `docker-filter` mounts Docker's socket in place of `docker-proxy`, which now reaches Docker only through it. It refuses what no Kaeso service needs: privileged containers, capabilities beyond Docker's default set, host devices and namespaces, writable mounts of the install's folder other than `compose.yaml`, pulls not pinned by digest, new networks over a range other than `EDGE_SUBNET`, and every call on another stack's containers.
- **Capabilities.** `caddy-init`, `updater-init` and the compose runner get `DAC_OVERRIDE` in place of `DAC_READ_SEARCH`, which can open the host's files by handle.
- **Your own services.** A service in `compose.override.yaml` that needs more than these limits can't be applied by the updater any more. Update such an install with the installer. The updater keeps Kaeso on a network you made by hand, such as one it shares with your proxy, but joins none that no service of Kaeso is on yet: run `docker compose up -d --wait` once after you add one.
- **Without the updater,** nothing changes: update as always ([update by hand](#update-by-hand)).

## Upgrading to 0.8.0

The former MCP tool names stop working in this release. Update scripts and client allowlists such as Claude Code's `permissions.allow` to use the current names from [the tool list](../api/mcp.md#tools). For example, change `get_orgs_org_projects_project_logs` to `get_project_logs`.

### Updates install automatically or manually

Instance admins choose again how new releases install, under **Settings** › **Instance** › **Updates** › **How updates install** ([choose how updates install](#choose-how-updates-install)):

- **Automatically** stays the default, so nothing changes for an install that updates in its window.
- **Manually** comes back: nothing installs until an instance admin presses **Update now**, which shows the release, its notes and a confirmation. **Check now** looks for releases at once.
- **Installs that took updates by hand before** were moved to automatic updates when Kaeso stopped offering the choice, and they stay automatic. To have such an install wait for you again, choose **Manually** after the upgrade.
- **The settings.** `KAESO_UPDATES_MODE` and `updates.mode` take `automatic` or `manual` again, without a warning, and set how a new install takes updates; `automatic` is the default. Releases 0.7.8 to 0.8.0 skipped any value; now any other value stops the gateway at startup, and through the updater the update ends **Not installed**, so check the value before you upgrade.
- **The Platform API.** `PATCH /platform/v1/instance/updates/settings` takes `mode: manual` again, and `GET /platform/v1/instance/updates` reports the mode. `next_auto_update_at` is `null` while updates are manual.
- **Rights.** Choosing automatic updates, and changing the release channel, the update window or the time zone while they are on, needs `instance.updates.apply` and a recent sign-in. Choosing manual updates, and changing the settings while they are on, needs only `instance.updates.manage`.

## The gateway's command is `kaeso-instance`

The gateway's command in its image is `kaeso-instance`, at `/usr/local/bin/kaeso-instance`. Commands you run in its container start with it:

```bash
docker compose exec gateway kaeso-instance setup-link
```

It is the only name. The earlier names, `kaeso-gateway` and `kaeso`, are gone from the image, and nothing answers to them. The image itself keeps its name, `ghcr.io/logicplanes/kaeso-gateway`, and so do the `gateway` service, its container and its Kubernetes Deployment.

- **Nothing to change** for Kaeso's `compose.yaml`, the Helm chart, the platform templates and the updater, also when an update goes back to the previous release. They start the image's own command.
- **Your own scripts**, cron jobs and runbooks that run `kaeso-gateway` or `kaeso` in the gateway's container stop working. Change them to `kaeso-instance` when you upgrade.
- **Your own health check or entrypoint** that names `/usr/local/bin/kaeso-gateway` or `/usr/local/bin/kaeso`, as in a `compose.override.yaml` or a task definition, fails on the new image. Change it to `/usr/local/bin/kaeso-instance` in the same step as the upgrade, or remove it and the image's own applies.
- **One command moved.** `instance admin-sso` is now `kaeso-instance sso instance-admins`.
- **An older release** has `kaeso-gateway` or only `kaeso`. Use that name in the commands these pages show.

## Upgrading to 0.7.5

> [!IMPORTANT]
> **Before you upgrade**, check four things: a gateway you run without Kaeso's Compose package or Helm chart needs a folder for its usage spool, a reverse proxy of your own must pass WebSocket upgrades and stream `/platform/`, budgets on an instance outside UTC move to its time zone, and allowed networks now hold agents and MCP portal sign-ins too, so Claude on the web stops working where a list leaves out its addresses.

What changes for the install:

- **Usage spool.** Each gateway journals the usage it hasn't written to PostgreSQL yet in `/var/lib/kaeso/spool`, so usage PostgreSQL can't take while a gateway stops, and the usage of a gateway that is killed or runs out of memory, waits there, and the next gateway counts it once ([usage spool](configuration.md#usage-spool)). An abrupt stop can lose usage still waiting for the journal to sync. With the spool `off`, all usage since the last successful PostgreSQL write is at risk. The Compose package, Coolify, Dokploy and CapRover keep it on the new volume `kaeso_gateway_spool`, the Helm chart in a folder of the pod's own, and the other platform templates turn it `off`. A gateway you run another way spools into its container, which a new container doesn't keep: mount a volume there, or set `KAESO_USAGE_SPOOL_DIR` to `off`.
- **Your own reverse proxy.** OpenAI's Realtime API at `/v1/realtime` is a WebSocket, and the request log shows running requests from an event stream under `/platform/`. Pass WebSocket upgrades on `/v1/`, and turn off response buffering for every path you send to the gateway ([your own reverse proxy](domains-and-tls.md#use-your-own-reverse-proxy)). The Compose package's Caddy does both.
- **Budgets in a time zone.** Hourly, daily, weekly and monthly budgets follow the organization's time zone, which is the instance's until an admin chooses another ([windows](../console/limits-and-budgets.md#windows)). On an instance in UTC nothing changes. Elsewhere, existing daily and monthly budgets now reset at the zone's midnight and on its 1st, instead of in UTC.
- **PostgreSQL failover.** A pooled connection to a server that vanished, as after a failover, no longer costs a console request a 503: the gateway checks each connection before use for at most 2 seconds and replaces the ones opened before it, and connections are replaced after 30 minutes. It also keeps no connection to an old primary that came back as a standby. For PostgreSQL that fails over, turn on the new settings `KAESO_POSTGRES_TCP_KEEPALIVE` and `KAESO_POSTGRES_TCP_USER_TIMEOUT`, so a statement whose server vanished fails after 30 seconds instead of waiting for good. They cost every statement some time and are off by default ([several gateways](scaling.md#when-postgresql-fails-over)).
- **Guardrails check every request with text.** A project's request guardrails now also check embeddings, reranking, decisions, image, video, speech, sound and music prompts, token counts and batch files ([what Kaeso checks](../console/guardrails.md#what-kaeso-checks)). A guardrail service sees these requests, tells them apart by the new `endpoint` field, and they wait for its answer.
- **Batches and guardrails.** A project with a reply guardrail can't upload batch files or create batches any more. In a project with request guardrails, a batch takes only a file they checked on upload, so upload a file from before the upgrade again ([batches](../api/batches.md#what-kaeso-checks)).
- **The gateway's command** has since become `kaeso-instance`, the only name ([the gateway's command](#the-gateways-command-is-kaeso-instance)).
- **Post-quantum TLS.** Every TLS connection the gateway and the updater open offers `X25519MLKEM768` first, and falls back to a classical group for a peer without it. The Compose package's Caddy also takes clients that offer only P-384, and the AWS template's load balancer moves to a post-quantum policy. `kaeso-instance tls check` shows what each address settles on ([post-quantum cryptography](post-quantum.md#check-an-install)).
- **Search engines.** The console and the gateway ask search engines and AI crawlers to stay away, with `robots.txt` and `X-Robots-Tag`. To let them index the sign-in page, set `KAESO_SEARCH_ENGINES` ([search engines](domains-and-tls.md#search-engines)).
- **Anonymous usage report.** Once a day, the gateway tells `update.kaeso.app` its version, update channel, how it runs, its CPU architecture and replica count, and the previous day's model requests as a range, without any identifier; never names, addresses or content. It's off until you agree: the console asks an instance admin once, with the exact report and two equal answers, and nothing is sent before a yes. Installs nobody signs in to send it only with `KAESO_USAGE_REPORT=on` in `.env`; `off` never sends it and doesn't ask ([what Kaeso sends home](usage-report.md)).
- **Send feedback.** Everyone signed in to the console finds **Send feedback** in the account menu. The gateway forwards what they write, signed with a key it makes at the first feedback, to `update.kaeso.app`; turning off the usage report leaves it on. To hide it, add `KAESO_FEEDBACK=off` to `.env` or turn it off under **Settings** › **Instance** › **Updates** ([feedback from the console](feedback.md)).
- **No version in requests to Kaeso's services.** The release check, the [model data](../kpmr/sync.md) fetch, the usage report and feedback send `User-Agent: kaeso-gateway` without the gateway's version. The version reaches `update.kaeso.app` only in the usage report an instance admin agreed to, and in feedback whose sender attaches the technical details.

What changes for apps:

- **Videos and image generations that never end.** A video or ElevenLabs image generation that hasn't ended a day after it started ends as `failed`, with the error code `expired` or ElevenLabs' `failure_reason` `timeout`, billed as its provider last said, and lets go of what it held of the budget ([videos](../api/videos.md#costs-and-logs)). Ones an earlier release stopped asking about end the first time the gateway looks after its jobs after the upgrade, and the request log shows each end as `videos/expired` or `flows/image/expired`.
- **Cost in replies.** A reply's usage carries `cost` for the Playground and for keys whose owner holds `costs.view`, on by default ([cost in replies](../api/replies.md#cost-in-replies)). A project whose apps refuse fields they don't know turns **Cost in replies** off in its settings.
- **Retries.** An error a retry can't fix carries `x-should-retry: false`. A used-up budget sends `Retry-After` with the seconds until it resets, and in OpenAI's formats it is 429 `insufficient_quota` instead of a rate limit ([retries](../api/errors.md#retries)).
- **Guardrail refusals** on the newly checked endpoints are 400 in the app's format, 498 in Cohere's rerank format; ElevenLabs and Deepgram apps get 400 where a refusal used to be 500.
- **Usage in Chat Completions streams.** With `stream_options.include_usage`, the usage comes once, in a last chunk with `choices: []`, and every chunk before it has `usage: null`, as OpenAI sends them.
- **Token counts** for a model whose provider can't count get Kaeso's estimate, marked `kaeso-adapted: count_estimated`, instead of a 400.
- **Alias names.** Creating or renaming an alias whose name differs from another alias only in case, `_` or `-` is refused. Existing pairs keep working by their exact names, and the console marks them **Name clash** ([names as apps show them](../console/aliases.md#names-as-apps-show-them)).
- **Console-only routes.** Project routes meant for console sessions, such as the Playground's, refuse project keys with platform access, org platform keys and agents with 403 `permission_denied`.
- **Allowed networks hold agents and portal sign-ins.** This can cut off agents that work today. In an organization or project with [allowed networks](../console/api-keys.md#allowed-networks), agents connected to Kaeso's MCP server and clients signed in to an MCP portal work only from inside those networks, as API keys do. Claude on the web, and any other client that reaches Kaeso from its maker's servers, stops working there unless the lists hold those servers' addresses. Console sessions aren't affected.
- **MCP tool names.** Kaeso's MCP server names a tool after its route without the ids the path repeats, so `get_orgs_org_projects_project_logs` is now `get_project_logs`, and no name is longer than 48 characters, which Gemini CLI no longer shortens. The former names are deprecated: a call by one still works in 0.7.x and stops working in the next minor release. Tool lists show only the new names, so client settings that allow tools by name, such as Claude Code's `permissions.allow`, need the new names now ([tools](../api/mcp.md#tools)).
- **MCP toolsets.** An agent connected to Kaeso's MCP server starts with the core tools: organizations and projects, usage, the request log and the requests running now, and a project's models, aliases and keys. Clients that send every listed tool with each model call, such as Codex and Gemini CLI, then send about a tenth of what they did. The agent reaches every other tool with `search_tools`, `describe_tools` and `call_tool`, and adds toolsets to its list with `enable_toolsets`. To list every tool as before, add `?toolsets=all` to the server's address ([toolsets](../api/mcp.md#toolsets)).

A gateway of 0.7.0 can't record usage once a later release has migrated the database. During a rolling update from 0.7.0, as on Kubernetes or a platform, it goes on answering requests, but what they use is missing from usage and budgets. Stop the 0.7.0 gateways before you update; 0.7.1 and later count correctly until they are replaced. Compose stops the old gateway before it starts the new one, so a Compose install doesn't see this.

## Upgrading to 0.7.0

> [!IMPORTANT]
> **Before you upgrade**, check three settings that 0.6.0 took and 0.7.0 refuses at startup. Look in `.env`, `compose.override.yaml`, the file `KAESO_CONFIG` names, or your platform's variables:
>
> - `KAESO_KPMR_INTERVAL` (`kpmr.interval`) below `5m`: set it to `5m` or longer, or remove it for `auto`.
> - `KAESO_MCP_SERVERS_SYNC_INTERVAL` (`mcp_servers.sync_interval`) below `1m`: set it to `1m` or longer, or remove it.
> - `KAESO_SMTP_USER` (`smtp.user`) without `KAESO_SMTP_PASSWORD` (`smtp.password`): add the password, or remove the user for a server without authentication.

| Setting | 0.6.0 | 0.7.0 |
| --- | --- | --- |
| `KAESO_KPMR_INTERVAL` (`kpmr.interval`) | Took any duration above zero, and synced at most every 5 minutes | `auto`, or at least `5m` |
| `KAESO_MCP_SERVERS_SYNC_INTERVAL` (`mcp_servers.sync_interval`) | Raised a shorter interval to a minute | At least `1m` |
| `KAESO_SMTP_USER` (`smtp.user`) | Sent mail without authentication when no password was set | Needs `KAESO_SMTP_PASSWORD`; for a server without authentication, remove the user |

A gateway with one of these settings stops at startup, before it touches the databases, and its error names the setting, the value and how to fix it. `kaeso-instance config check` prints the same error ([the gateway keeps restarting](troubleshooting.md#the-gateway-keeps-restarting)). How an update with such a setting ends:

- **Through the updater:** the update stops before it switches anything, puts `compose.yaml` back, and 0.6.0 keeps running. **Settings** › **Instance** › **Updates** lists the update as **Not installed**, with the reason that your Compose files have changes the updater can't apply; `GET /platform/v1/instance/updates/jobs` and `docker compose logs updater` show the refusal, which names the setting. Correct the setting, apply it with `docker compose up -d --wait`, and update again; an automatic update tries again in the next window. When `KAESO_CONFIG` names a file the updater can't read from the install's folder, such as one in a named volume, the update stops the same way: update with the installer instead.
- **With the installer:** it checks the settings with the new gateway before it stops the old one, prints the error, puts `compose.yaml` back and leaves 0.6.0 running. Run again after an update that stopped before 0.7.0 started, such as on a failed image download, it checks the settings again before it starts 0.7.0.
- **By hand or on a platform:** the new gateway stops at startup. Correct the setting and run `docker compose up -d --wait`, or deploy again.

In 0.7.0, an empty `KAESO_CONFIG` counts as unset, like every other variable, where 0.6.0 stopped.

On a platform that starts the new gateway before it stops the old one, such as Render, Railway or DigitalOcean App Platform, the old gateway can't add its last requests to the daily usage totals once the new one has migrated the database. **Analytics** and spend budgets then miss those requests; the request log keeps them.

## Next steps

- [Backups and master keys](backups.md): Back up before every upgrade.
- [How an install works](how-it-works.md#names-that-stay): See the names every release keeps, so an upgrade finds your data.

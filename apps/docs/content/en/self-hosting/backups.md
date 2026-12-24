---
title: Backups and master keys
description: Back up the databases and master keys, restore them, and rotate the master key.
nav: Backups
order: 12
---

Back up three things, two with request logs off, and keep the master keys apart from the database backups:

| What | Holds | Without a backup |
| --- | --- | --- |
| PostgreSQL | Users, organizations, projects, keys, encrypted provider keys, catalogues, limits, usage and audit logs | The install is gone |
| ClickHouse | Request logs | Log history is gone; usage, limits and budgets don't depend on it |
| Master keys | The keys that encrypt stored provider keys | Every provider key must be entered again |

Valkey holds only counters, caches and short-lived data, and needs no backup. The gateway rebuilds missing budget counters from PostgreSQL, and rate windows start over.

## Back up PostgreSQL

Dump the database while Kaeso runs:

```bash
docker compose exec -T postgres \
  pg_dump -U kaeso -Fc kaeso > kaeso-$(date +%F).dump
```

## Restore PostgreSQL

Restore a dump into an empty database, never over the one in use. `pg_restore --clean` replaces only what the dump knows. Over a database that a newer release has migrated, it leaves tables of both releases behind, and no later update can migrate them.

These commands restore the dump into a new database beside the old one and swap the two once the whole dump is in. They work on an existing install and on a new server alike:

```bash
docker compose stop gateway
docker compose exec -T postgres createdb -U postgres -O kaeso kaeso_restored &&
  docker compose exec -T postgres \
    pg_restore -U kaeso -d kaeso_restored --exit-on-error < kaeso-2026-10-15.dump &&
  docker compose exec -T postgres psql -U postgres -v ON_ERROR_STOP=1 \
    -c 'ALTER DATABASE kaeso RENAME TO kaeso_before' \
    -c 'ALTER DATABASE kaeso_restored RENAME TO kaeso' &&
  docker compose exec -T valkey valkey-cli flushall
```

The last command prints `OK`. Then start the gateway of the release the dump comes from, or of a newer one, which migrates the restored database. To go back to an older release, leave the gateway stopped and go on with [downgrade](upgrades.md#downgrade).

```bash
docker compose start gateway
```

- **When a command fails,** the ones after it don't run and `kaeso` is still the database from before. Correct the cause, remove the unfinished copy with `docker compose exec postgres dropdb -U postgres --if-exists kaeso_restored`, and run the commands again.
- **The database from before** stays as `kaeso_before`, so the disk needs room for both. Once you have signed in and called a model, remove it with `docker compose exec postgres dropdb -U postgres kaeso_before`. The next restore needs its name.
- **If you restored over a newer database with `pg_restore --clean` before,** the older release runs, but the next update stops with an error such as `relation "org_groups" already exists`. Restore the same dump again with these commands, and the install updates again. What was added since the first restore is lost.

To restore on a new server:

1. Put `compose.yaml`, `.env`, `master-keys` and, if you have one, `compose.override.yaml` back in the install's folder, and give `master-keys` to the gateway's user as in [create the master key](installation.md#create-the-master-key).
2. Start only the stores this needs with `docker compose up -d --wait postgres valkey`.
3. Restore the dump with the commands above.
4. Start the rest with `docker compose up -d --wait`.

### What a restore changes

- **PostgreSQL** is as it was at the backup. Everything since then is lost: usage, audit logs, and new or changed people, projects, keys and settings. What you removed since is back, so revoke those keys and remove those members again. A provider account you sign in to, instead of giving Kaeso a key, may need connecting again.
- **Valkey** starts empty. The gateway rebuilds budget counters from the restored usage, so spending since the backup no longer counts. Rate windows start over, and running conversations go on without the reasoning Kaeso kept for them. Without `flushall`, keys and limits from after the backup could still apply for a while.
- **ClickHouse** isn't part of the dump and keeps its request logs, those since the backup too. Only an older release needs [ClickHouse set back](#set-clickhouse-back) as well.

### PostgreSQL you run yourself

With a managed PostgreSQL or a server of your own, stop every gateway first. When you can create databases there, create an empty one that the gateway's user owns, restore into it, and point `KAESO_POSTGRES_URL` at it:

```bash
pg_restore -d "$NEW_DATABASE_URL" --no-owner --exit-on-error < kaeso-2026-10-15.dump
```

When you can't, empty the one you have. The first command keeps a copy of it, which you can restore the same way if something goes wrong:

```bash
pg_dump -Fc "$KAESO_POSTGRES_URL" > kaeso-before.dump &&
  psql "$KAESO_POSTGRES_URL" -v ON_ERROR_STOP=1 --single-transaction \
    -c 'SET client_min_messages TO warning' \
    -c 'DROP SCHEMA public CASCADE' -c 'CREATE SCHEMA public' &&
  pg_restore -d "$KAESO_POSTGRES_URL" --no-owner --exit-on-error < kaeso-2026-10-15.dump
```

The database must hold nothing but Kaeso, and the user must own it. Then empty Valkey, or delete the keys under [`KAESO_VALKEY_KEY_PREFIX`](configuration.md#databases) when others use it too, and start the gateways.

## Back up ClickHouse

An install with request logs off has no ClickHouse to back up, and one that uses your own ClickHouse backs it up with the rest of it ([choose how to keep request logs](installation.md#choose-how-to-keep-request-logs)).

For the bundled ClickHouse, use ClickHouse's `BACKUP` command with a disk set up for backups, or a tool such as `clickhouse-backup`. On a small install, you can also stop ClickHouse and copy its volume:

```bash
docker compose stop clickhouse
```

Copy the `clickhouse` volume with your usual volume backup, then run `docker compose start clickhouse`. While ClickHouse is down, requests keep working, and their log rows wait in the gateway's memory, up to `KAESO_LOGS_BUFFER_SIZE`.

## Set ClickHouse back

An older release writes no request logs into a ClickHouse database that a newer one has migrated. Do one of these with the gateway stopped:

- **With a copy from before the upgrade:** stop ClickHouse, put the copy back as the whole content of the `clickhouse` volume, and start ClickHouse again. Logs since the copy are lost.
- **Without one:** set the newer database aside and start with an empty one, which the gateway fills with its tables. The console then shows no request logs from before; usage, limits and budgets don't depend on them.

```bash
docker compose exec -T clickhouse clickhouse-client \
  -q 'RENAME DATABASE kaeso TO kaeso_before; CREATE DATABASE kaeso'
```

The logs from before stay in `kaeso_before` and take their disk space until you run `docker compose exec clickhouse clickhouse-client -q 'DROP DATABASE kaeso_before'`; the next time needs that name again. With a ClickHouse of your own, create an empty database and name it in `KAESO_CLICKHOUSE_DATABASE` instead.

## Keep the master keys safe

The master keys are the file `master-keys` next to `compose.yaml`. A stored provider key records only the id of the master key that encrypts it, so a database backup can't decrypt provider keys without its master keys. Keep a copy in a password manager or a secrets store, not next to the database dumps.

## Rotate the master key

`master-keys` holds one or more keys separated by commas, the active key first: `k7c21e9d04a:…,k3f9a01bc2d:…`. Kaeso encrypts new secrets with the first key and decrypts older ones with theirs.

1. Generate a new key and write it in front of the old one. Writing into the existing file keeps its owner and mode. Nothing is written unless both keys were read, and the shell forgets both afterwards:

```bash
new=$(docker compose exec -T gateway kaeso-instance master-key generate) &&
  old=$(sudo cat master-keys) &&
  printf '%s,%s\n' "$new" "$old" | sudo tee master-keys > /dev/null
unset new old
```

2. Recreate the gateway, so it reads the new file:

```bash
docker compose up -d --wait --force-recreate gateway
```

3. Re-encrypt every stored secret with the new key:

```bash
docker compose exec gateway kaeso-instance master-key rewrap
```

The command reports how many secrets each key id still encrypts, and which old ids nothing uses any more.

4. Remove the unused old key from `master-keys`, and recreate the gateway with the command from step 2. With several gateway instances, wait until every instance runs with the new list first. The unsubscribe links in emails sent before the rotation are signed with the old key and stop working once it is removed, so you can keep it a while longer for them.

> [!WARNING]
> The gateway doesn't start while stored secrets use a key id that isn't configured. Never remove a key before `rewrap` reports it unused.

## Next steps

- [Upgrades](upgrades.md): Update to a new release, with a backup to go back to.
- [Health and metrics](monitoring.md): Watch the install for problems.

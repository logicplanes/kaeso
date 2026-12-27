---
title: Instance list and sign-ins
nav: Instance list
description: Where kaeso keeps your instances and sign-ins on macOS, Linux and Windows, and the format of the instance list's file.
order: 3
---

`kaeso` keeps two things on your machine: the list of your instances, in one JSON file, and your sign-ins, in the operating system's credential store. The file never holds a token, so you can read, copy and back it up.

```json
{
  "version": 1,
  "current": "01a2517e-5512-724f-8397-aa2b6f7d8076",
  "instances": [
    {
      "id": "01a2517e-5512-724f-8397-aa2b6f7d8076",
      "name": "Example",
      "url": "https://kaeso.example.com",
      "added_at": "2026-12-07T10:00:00Z",
      "last_opened_at": null
    }
  ]
}
```

## Where the list is

The file is `instances.json` in Kaeso's settings folder:

| System | Folder |
| --- | --- |
| macOS | `~/Library/Application Support/Kaeso` |
| Linux | `$XDG_CONFIG_HOME/kaeso`, or `~/.config/kaeso` when that is unset or not an absolute path |
| Windows | `%APPDATA%\Kaeso` |

`KAESO_CONFIG_DIR` names another folder. `kaeso instance list --json` prints the file's path as `file`. On macOS and Linux, the command creates the folder for you alone (mode `0700`) and the file readable by you alone (`0600`).

## File format

The file is one UTF-8 JSON object.

#### `version`

Integer · required

The format's version, now `1`. `kaeso` refuses a file with a higher version and asks you to update.

#### `current`

UUID or `null`

The `id` of the instance that `kaeso` commands run against. Opening an instance in an app doesn't change it.

#### `instances`

Array

Your instances, in your order: new ones go last, and the app can move them.

#### `id`

UUID · required

The instance's identity on this machine, written in lowercase with hyphens. It never changes, and sign-ins are stored under it.

#### `name`

Text · required

What you call the instance, 1 to 100 characters.

#### `url`

Text · required

The instance's origin: scheme, host and, unless it is the scheme's default, port, without a path or a final slash. Two entries never share an origin.

#### `added_at`

RFC 3339 time in UTC · required

When the instance was added.

#### `last_opened_at`

RFC 3339 time in UTC, or `null`

When you last signed in to the instance, made it the current one or opened it in the app. The app starts with the newest.

A program keeps every field it doesn't know, in the object and in each instance, when it writes the file. That way, an app can keep fields of its own beside these.

## The list in the Kaeso app

The [Kaeso app for Windows and Linux](../console/desktop-app-windows-linux.md#share-instances-with-kaeso) reads and writes the same file and looks for changes twice a second. It keeps each instance's cookies and storage in a folder named after the `id`.

`kaeso instance remove` takes an instance off the list, and the app then deletes that folder: at once when it runs, otherwise when it next starts. Removing an instance in the app deletes the sign-in stored for it here, from the credential store and from `credentials.json`, without ending it at the instance.

## Writing the file

Several programs may change the list at once, so each one follows the same steps:

1. Open `instances.lock` in the same folder, creating it when missing, and take an exclusive advisory lock on it: `flock` on macOS and Linux, `LockFileEx` on Windows.
2. Read `instances.json`.
3. Write the new content to a temporary file in the same folder, and rename it over `instances.json`.
4. Release the lock.

A reader needs no lock, because the rename replaces the file at once. `kaeso` waits up to 10 seconds for the lock. Nothing ever deletes `instances.lock`.

## Local installs

`kaeso up` keeps each install in a folder of its own, `local/<name>`, beside the list. The folder holds what [the installer](../self-hosting/installation.md) writes: `compose.yaml`, `.env` with the install's passwords, the `master-keys` file and `compose.override.yaml` with its port. `docker.json` names the Docker that holds its data. The install's data is in Docker volumes of the Compose project `kaeso-<name>`.

An install is the instance in the list whose `url` is `http://localhost:<port>`, with the port from the install's `.env`. The list has no field of its own for it.

> [!IMPORTANT]
> Back up `master-keys` with the data. Without it, nothing reads the secrets the install has stored.

## Where sign-ins are kept

A sign-in is an access token and a refresh token. `kaeso` renews the access token by itself and keeps both in your system's credential store:

| System | Store |
| --- | --- |
| macOS | Keychain |
| Linux | Secret Service, such as GNOME Keyring or KWallet |
| Windows | Credential Manager |

Each entry has the service `app.kaeso.cli` and the instance's `id` as its account.

After you install a newer `kaeso`, macOS may ask whether it may use the sign-in an earlier one saved. When the store takes longer than two seconds to answer, `kaeso` says it is waiting for it (with `--json`, the event `waiting_for_credential_store` on standard error); choose **Always Allow** so it doesn't ask again. After two minutes without an answer it stops with exit code `1` and says how to go on: allow `kaeso` when the system asks, or delete the `app.kaeso.cli` items and sign in again, or use `KAESO_CREDENTIAL_STORE=file`.

When the store can't be used, as on a server without Secret Service, `kaeso` keeps sign-ins in `credentials.json` beside the list, readable by you alone. `kaeso whoami` shows which of the two holds a sign-in. `KAESO_CREDENTIAL_STORE` decides:

| Value | Sign-ins go to |
| --- | --- |
| `auto` | The credential store, or the file when the store can't be used; a store that doesn't answer is an error, but a sign-in it can't take in time goes to the file |
| `keyring` | The credential store only; the command fails without it |
| `file` | The file only |

> [!IMPORTANT]
> `credentials.json` holds tokens as plain text. Keep it out of backups and images you share, and prefer `KAESO_TOKEN` in CI.

`kaeso logout` ends the sign-in at the instance and removes it from the store and the file.

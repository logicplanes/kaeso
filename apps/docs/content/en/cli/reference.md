---
title: Commands
description: Every kaeso command with its options, the environment variables, the JSON output and the exit codes.
order: 2
---

`kaeso` takes a command and its options: `kaeso <command> [options]`. `kaeso --help` and `kaeso <command> --help` print the same reference in your terminal.

```bash
kaeso instance list --json
```

## On every command

#### `--instance`, `-i`

Text · default: the current instance

The instance the command runs against: its name, its address, or its id. A name is matched without regard to case.

#### `--json`

Flag

Prints the result as JSON on standard output and never asks a question ([JSON output](#json-output)).

#### `--help`, `-h`

Flag

Prints the command's help. `kaeso --version` prints the version alone; [`kaeso version`](#kaeso-version) adds what it was built from.

## Instances

#### `kaeso instance add <address>`

Options: `--name`, `--no-use`

Checks that Kaeso answers at the address and adds it to your list. An address without a scheme uses HTTPS; addresses on this machine or the local network use HTTP. `--name` sets the name, by default one from the address. Two instances can't share a name. The new instance becomes the current one unless you pass `--no-use`. Adding an address that is already listed changes nothing.

#### `kaeso instance list`

Alias: `ls`

Lists your instances with their address, whether you are signed in, and when you last used each. `*` marks the current one.

#### `kaeso instance use <instance>`

Alias: `switch`

Makes an instance the current one.

#### `kaeso instance rename <instance> <name>`

Gives an instance another name, of at most 100 characters.

#### `kaeso instance remove <instance>`

Alias: `rm` · option: `--yes`, `-y`

Signs out of an instance and takes it off your list. On a terminal the command asks first; `--yes` skips the question. Without a terminal, or with `--json`, it never asks.

#### `kaeso instance current`

Alias: `show`

Shows the instance commands run against.

## Sign-in

#### `kaeso login [instance]`

Alias: `sign-in` · options: `--device`, `--no-browser`

Signs in through your browser. The instance is one from your list or the address of a new one, which the command adds; by default the current one. An instance you name becomes the current one. `--no-browser` prints the sign-in address instead of opening it. `--device` shows a code to enter at the instance's `/device` page on any device.

#### `kaeso logout`

Alias: `sign-out`

Ends the sign-in at the instance and removes it from this machine.

#### `kaeso whoami`

Shows who is signed in to the instance, where the sign-in is kept, and your organizations.

## Resources

#### `kaeso org list`

Alias: `ls`

Lists the organizations the sign-in sees, with your role in each.

#### `kaeso project list`

Alias: `ls` · options: `--org`, `--archived`, `--limit`

Lists an organization's projects. `--org` takes the organization's name or id and is needed only when you belong to several. `--archived` includes archived projects, and `--limit` stops after that many.

## Local installs

These commands need Docker ([run Kaeso on your machine](local.md)). All but `kaeso up` and `kaeso local` act on the install that `--instance` names, otherwise on the current instance's install, or on the only one.

#### `kaeso up [name]`

Options: `--port`, `--version`, `--no-open`, `--no-use`, `--no-updater`

Starts the install with that name, by default `local`. The first time, it installs Kaeso first, adds it to your list, makes it the current instance and opens the setup link. `--port` sets the port, by default the first free one from 8080, and `--version` the release, by default the newest stable one. `--no-open` only prints the setup link, `--no-use` keeps the current instance, and `--no-updater` leaves the updater out.

#### `kaeso down`

Stops the install and keeps its data.

#### `kaeso restart [service…]`

Restarts the install, or only the services you name, such as `gateway`.

#### `kaeso status`

Shows whether the install runs, its address, version and folder, and the state of each service.

#### `kaeso logs [service…]`

Options: `--follow`, `-f` · `--tail` · `--since` · `--timestamps`, `-t`

Prints what the services logged, by default the last 100 lines of each. `--follow` keeps printing, `--tail` sets the number of lines, and `--since` takes a duration such as `10m` or a timestamp. With `--json`, each line is an object with `service` and `line`.

#### `kaeso update`

Options: `--version` · `--yes`, `-y`

Updates the install to the newest stable release, or to the one `--version` names. It never moves to an earlier release. `--yes` agrees to a release whose notes list steps by hand; without it, and without a terminal or with `--json`, such an update ends with exit code 11.

#### `kaeso admin <command…>`

Runs a command of the install's `kaeso-instance` binary and passes its arguments on unchanged, so options of `kaeso` go before `admin`. With `--json`, the result has `exit_code`, `stdout` and `stderr`.

#### `kaeso local list`

Alias: `ls`

Lists the installs on this machine with their state, address and version. `*` marks the current instance's install.

#### `kaeso local remove [name]`

Alias: `rm` · option: `--yes`, `-y`

Deletes an install with all of its data and takes it off your list. On a terminal, the command asks you to type the install's name; `--yes` skips the question. Without a terminal, or with `--json`, it deletes only with `--yes`.

## The command itself

#### `kaeso version`

Shows the version, the commit and its date, the system the command was built for, the compiler, where the command lies, and how it is updated. With `--json` the fields are `version`, `commit`, `commit_date`, `target`, `rustc`, `path`, `installed_by` and `upgrade_command`.

#### `kaeso upgrade`

Options: `--check`, `--to`, `--force`

Installs the newest release of `kaeso` over the command you run, after it checked the download ([update the command](install.md#update-the-command)). `--check` only says whether a newer release exists. `--to` names the release to install, also an older one, and `--force` installs the release again when it is the one in use.

When a package installed the command, `kaeso upgrade` fails with exit code 1 and names the package's own update. It never changes an instance.

#### `kaeso man`

Option: `--dir`

Prints the manual page of `kaeso`. `--dir` writes one page per command into that folder instead, such as `kaeso-upgrade.1`.

#### `kaeso completions <shell>`

Shells: `bash`, `elvish`, `fish`, `powershell`, `zsh`

Prints the completion script for the shell ([set it up](install.md#read-the-manual-and-complete-commands)).

## Environment variables

#### `KAESO_INSTANCE`

Text

The instance to use, as `--instance`. The option wins when both are set.

#### `KAESO_TOKEN`

Text

An access token to use instead of the stored sign-in. The command never renews or stores it.

#### `KAESO_CREDENTIAL_STORE`

`auto`, `keyring` or `file` · default: `auto`

Where sign-ins are kept ([where sign-ins are kept](instance-list.md#where-sign-ins-are-kept)).

#### `KAESO_CONFIG_DIR`

Path

The folder that holds the instance list, instead of [your system's folder](instance-list.md#where-the-list-is).

#### `KAESO_DOWNLOAD_URL`

URL · default: `https://github.com/logicplanes/kaeso/releases`

A copy of Kaeso's releases that `kaeso upgrade` and the installers download from. It must use HTTPS.

#### `KAESO_LANG`

`en`, `de` or `zh` · default: your system's language

The language of help, messages and errors. JSON keys and error codes are the same in every language.

#### `NO_COLOR`

Any value but an empty one

Turns colors off. The command uses colors only on a terminal.

## JSON output

With `--json`, a command that succeeds prints one JSON document on standard output; `--help` and `--version` stay plain text. Lists are objects with a named array, such as `instances`, `organizations` or `projects`, so fields can be added later.

A command that fails prints nothing on standard output and this object on standard error:

```json
{
  "error": {
    "code": "sign_in_needed",
    "exit_code": 4,
    "message": "You aren't signed in to Example.",
    "hint": "Sign in with `kaeso login --instance \"Example\"`.",
    "request_id": null
  }
}
```

`request_id` is the instance's request id when the instance refused the request. While `kaeso login --json` waits, it prints one line on standard error: `{"event":"authorize_url","url":…}`, or with `--device` an event `device_code` with `user_code`, `verification_uri`, `verification_uri_complete` and `expires_in`. `kaeso up --json` and `kaeso update --json` print the events `installing`, `pulling`, `starting` and `updating` the same way.

## Exit codes

| Code | `code` in JSON | Meaning |
| --- | --- | --- |
| 0 | | Done |
| 1 | `failed` | Failed for another reason |
| 2 | `usage` | Wrong command, option or value |
| 3 | `no_instance` | No instance is chosen, or the named one isn't in your list |
| 4 | `sign_in_needed` | Not signed in, or the sign-in has ended |
| 5 | `permission_denied` | The sign-in may not do this |
| 6 | `not_found` | The resource doesn't exist |
| 7 | `conflict` | The change conflicts with the resource's state |
| 8 | `rate_limited` | Too many requests |
| 9 | `unreachable` | The instance doesn't answer, or isn't Kaeso |
| 10 | `instance_error` | The instance failed |
| 11 | `cancelled` | You declined a question or denied the sign-in |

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

#### `--events`

Flag · needs `--json` · for `up`, `down`, `restart`, `update`, `local servers` and `local remove`

Prints one line of JSON for each thing that happens, for a program that shows the progress ([events](#events)).

#### `--help`, `-h`

Flag

Prints the command's help. `kaeso --version` prints the version alone; [`kaeso version`](#kaeso-version) adds what it was built from.

## Instances

#### `kaeso instance add <address>`

Options: `--name`, `--no-use`

Checks that Kaeso answers at the address and adds it to your list. An address without a scheme uses HTTPS; addresses on this machine or the local network use HTTP.

`--name` sets the name, by default one from the address. Two instances can't share a name. The new instance becomes the current one unless you pass `--no-use`. The first instance of an empty list always does. Adding an address that is already listed changes nothing.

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

Signs in through your browser. The instance is one from your list or the address of a new one, which the command adds; by default the current one. An instance you name becomes the current one.

`--no-browser` prints the sign-in address instead of opening it. `--device` shows a code to enter at the instance's `/device` page on any device.

#### `kaeso logout`

Alias: `sign-out`

Ends the sign-in at the instance and removes it from this machine.

#### `kaeso whoami`

Shows who is signed in to the instance, where the sign-in is kept, and your organizations.

## Coding tools

#### `kaeso setup [tool…]`

Options: `--org`, `--project`, `--models`, `--expires`, `--repo`, `--managed`, `--dry-run`, `--undo`, `--force`, `--yes`, `--no-status-line`, `--chain-status-line`, `--no-web-search`

Connects `claude-code`, `codex`, `opencode` and `gemini-cli`, by default every one found on this machine, to a project with a key of its own for each, and writes their settings. It signs in first when the machine isn't signed in to the instance. `--undo` puts the settings back and archives the keys ([connect coding tools](setup.md)).

#### `kaeso setup key <tool>`

Options: `--slot`

Prints the key of `claude-code` or `codex` for the tool, which runs this command for it; `--slot` names a repository's setup. It refuses to print to a terminal.

#### `kaeso setup headers`

Options: `--parent`, `--dir`

Prints the repository and branch of the git checkout in the current folder, in `--dir`, or with `--parent` in the folder of the program that runs the command, as the JSON headers `kaeso-repository` and `kaeso-branch`; `{}` outside a checkout. Claude Code and the OpenCode plugin that `kaeso setup` writes run it ([repository and branch](setup.md#repository-and-branch)).

#### `kaeso setup status`

Options: `--line`, `--slot`, `--then`

Lists the budget closest to used up of every tool `kaeso setup` set up on this machine. `--line <tool>` prints one short line for the tool's status line, or nothing when no budget applies; `--then` runs another status line command first and shows Kaeso's part after its output ([budget in Claude Code's status line](setup.md#budget-in-claude-codes-status-line)).

## Resources

Commands for what an instance holds read the same for every resource: `kaeso <resource> <verb>`. Most resources also take their plural, such as `kaeso keys list`. `kaeso <resource> <verb> --help` lists every option of a command.

```bash
kaeso key list --project "Checkout assistant"
kaeso key create deploy --expires 90
```

### What the commands share

#### `list`, `show`, `create`, `update`, `delete`

Aliases: `ls` for `list`, `get` for `show`, `rm` for `delete`

The verbs every resource uses where the instance has them. A resource that is archived instead of deleted has `archive`. `show`, `update` and `delete` take the name or the id; when two share a name, the command asks for the id.

#### `--org`, `--project`

Text · default: your only organization, its only project

The organization and the project a command works in, by name or id. You need `--org` only when you belong to several organizations, and `--project` only when the organization has several projects.

#### `--limit`, `--after`

On lists the instance returns in pages · default: everything

`--limit` stops a list after that many rows. When more remain, the command prints the cursor to pass to `--after`; with `--json` it is `next_cursor`.

#### `--yes`, `-y`

Flag

Skips the question before a command deletes, archives or replaces a secret. Without a terminal, or with `--json`, the command never asks and fails with exit code `2` unless you pass `--yes`.

#### `--body`

JSON text, `@FILE` or `-` for standard input

The resource as JSON, for resources with more fields than options: custom providers, guardrails, MCP servers, prompt versions and evals. The fields are those of the [Platform API](../api/platform-api.md). Options you also pass win over the same fields of the body.

#### `--output`, `-o`

Path · on `export`

Writes an export to a file instead of standard output.

### Secrets

A command that creates or replaces a secret prints it once: `key create`, `key rotate`, `source create`, `source rotate`, `guardrail secret`, `webhook create`, `webhook secret` and `shared-link create`. With `--json` the secret is a field of the result. No other command shows it again, and the command never writes it to a file or a log.

`provider-key create` and `provider-key replace` read a provider's key from `--secret-file`, a file or `-` for standard input, so the key never appears in your shell history.

### Organizations and projects

#### `kaeso org`

Verbs: `list`, `show`, `update`, `delete`, `restore`, `leave`

Organizations you belong to. `update` sets `--name`, `--currency` and `--limits-time-zone`. `delete` schedules the organization for deletion, and `restore` takes that back during the grace period.

#### `kaeso project`

Verbs: `list`, `show`, `create`, `update`, `archive`

An organization's projects. `list --archived` includes archived projects. `update` sets `--name` and `--retries`.

### People and access

#### `kaeso member`

Verbs: `list`, `show`, `add`, `update`, `remove`

Members of the organization, or with `--project` of a project. `add` puts a member of the organization into a project. `--role`, `--add-right` and `--remove-right` set what the member may do.

#### `kaeso invite`

Verbs: `list`, `show`, `create`, `resend`, `delete`

Invitations to the organization. `create` takes the email address and `--role`.

#### `kaeso group`

Verbs: `list`, `show`, `create`, `update`, `grants`, `add`, `remove`, `delete`

The organization's groups, from SCIM, sign-ins or made in Kaeso. `list --member` lists someone's groups. `grants` sets the organization role (`--role`) and the roles in projects (`--projects`, as JSON with an optional model list per project) that the group gives; it replaces what the group gave. `add` and `remove` change the members of a group made in Kaeso; SCIM and sign-ins set the others. [How groups work](../console/groups.md)

#### `kaeso role`

Verbs: `list`, `show`, `create`, `update`, `delete`

Built-in and custom roles. `create` takes `--scope`, `org` or `project`, and the `--rights` of the role.

The CLI signs in as an agent. Agents cannot grant `tools.use`, even when you own the organization. [Manage roles with this right in the console](../console/members-and-roles.md#create-a-custom-role).

#### `kaeso key`

Verbs: `list`, `show`, `create`, `rename`, `rotate`, `networks`, `enable`, `disable`, `archive`

A project's API keys. `list --mine` lists your keys in every project, and `archive --mine` archives one of them without the right to manage the project's keys. `create --service-account` makes the key a service account's. `--expires` ends a new key after 1, 7, 30 or 90 days or when a day such as `2027-03-31` starts in the instance's time zone; without it, a key never expires, which the organization or project can forbid. `rotate` replaces a key, and `--grace-hours` keeps the old one working for that long.

#### `kaeso service-account`

Verbs: `list`, `show`, `create`, `update`, `archive`

A project's service accounts. `archive` also archives the account's keys.

#### `kaeso platform-key`

Verbs: `list`, `show`, `enable`, `disable`, `archive`

The organization's keys for the Platform API.

### Providers and models

#### `kaeso provider`

Verbs: `list`, `custom list`, `custom show`, `custom create`, `custom update`, `custom delete`

The providers Kaeso knows, and under `custom` the organization's own providers, which `create` and `update` take as `--body`.

#### `kaeso provider-key`

Verbs: `list`, `show`, `create`, `update`, `replace`, `check`, `default`, `assign`, `delete`

The provider keys an organization stores. `check` asks the provider whether the key works, `default` makes it the provider's default, and `assign` names the projects that use it.

#### `kaeso model`

Verbs: `list`, `show`, `add`, `update`, `search`, `check`, `delete`

A project's model catalogue. `search` finds models the project could add, and `add` takes one with `--provider`. `check` asks the providers which models they still serve.

#### `kaeso alias`

Verbs: `list`, `show`, `create`, `update`, `delete`

A project's aliases. `--model` sends every request to one model; `--route` takes a whole [alias route](../concepts/alias-routes.md) as JSON.

#### `kaeso limit`

Verbs: `list`, `show`, `create`, `update`, `delete`

Limits and budgets of the organization, or with `--project` of a project. `create` takes `--kind`, `--amount` and `--period`; `--hard` refuses requests past the limit, and `--alert-at` sets the percentages that notify. Without `--project`, `--group` counts one group's members, together or with `--each-member true` each on their own. `list` and `show` name the group such a limit applies to, as `group Engineers` or `each member of Engineers`; a sign-in that may not see the organization's groups gets the group's id.

#### `kaeso agent-protection`

Verbs: `show`, `update`

With `--project`, how the project protects its agent sessions against loops, repeated errors, stalls and bursts. `update` changes only what it names: `--repeats`, `--errors`, `--stalls` and `--bursts` take `off`, `alert`, `slow` or `stop`, `--repeats-after` and the like how many in a row trip a rule, and `--recommended` starts from Kaeso's recommended settings ([agent protection](../console/agent-protection.md)).

#### `kaeso session`

Verbs: `list`, `stop`, `resume`

With `--project`, `list` shows the agent sessions that are stopped or slowed down now. `stop <session>` stops a session by the id its client sends, such as Claude Code's: its running requests end, and later ones are refused until `--minutes` pass or `resume <session>` lets it go on. It needs the right `sessions.stop`.

#### `kaeso price`

Verbs: `list`, `history`, `set`, `unset`, `cancel`

The prices a project pays for its models ([project prices](../concepts/currencies.md#project-prices)). `set` takes the provider, `--model`, prices such as `--input` and `--output` per million tokens and `--search` per web search in `--currency`, `--percent` of KPMR's price for the prices left out, or without `--model` for every model of the provider, and `--starts` for a later start; `--body` adds long-context and other unit prices as JSON, such as `{"prices":{"price_tiers":[…]}}`. A new price replaces the whole one in force, so name every price that is to stay. `unset` ends a price, and `cancel` takes back a scheduled one before it starts.

### Usage and logs

#### `kaeso usage`

Verbs: `today`, `show`, `split`, `timeline`

Requests, tokens and cost of the organization, or with `--project` of a project. `--from` and `--to` set the time range, as days such as `2026-01-31`, `today` or `yesterday` in the instance's time zone, and `--by` the grouping. Costs carry their currency. Where an option takes a time, as for `kaeso request` and `kaeso audit`, it also takes a day; a day given to `--to` includes that day. `today` shows today beside a usual day, where the month will end and how many things wait for somebody. `split` lists the `--top` largest groups of `--by` and all others, each with its change since the period before; `--top-by` says what makes a group large.

#### `kaeso request`

Verbs: `list`, `show`, `follow`, `export`, `errors`

A project's logged requests. `list`, `follow` and `export` share their filters, such as `--status`, `--failed`, `--model`, `--key` and `--min-cost`. `follow` prints each request as it starts and ends until you press Ctrl+C; with `--json` it prints one JSON event per line. `export` writes NDJSON, and `errors` groups failed requests by cause.

#### `kaeso audit`

Verbs: `list`, `show`, `export`

Audit events of the organization, or with `--project` of a project. `--actor`, `--action`, `--target`, `--from` and `--to` filter them; `--actor` takes a member's email address, or the id of a user or a key. Tables name members by email address and agents by name. `export` writes NDJSON.

### More of a project

#### `kaeso prompt`

Verbs: `list`, `show`, `create`, `update`, `archive`, `versions`, `publish`

The project's prompt library. `publish` adds a version, given as `--body`.

#### `kaeso dataset`

Verbs: `list`, `show`, `create`, `update`, `archive`, `items`, `export`

The project's datasets. `export` writes JSON Lines, one item per line.

#### `kaeso eval`

Verbs: `list`, `show`, `start`, `cancel`, `export`

The project's evals. `start` takes the eval as `--body`, and `export` writes the results as CSV.

#### `kaeso source`

Verbs: `list`, `show`, `create`, `update`, `rotate`, `archive`

The project's sources of requests from other tools. `create` takes `--kind`.

### More of an organization

#### `kaeso guardrail`

Verbs: `list`, `show`, `create`, `update`, `secret`, `delete`

The organization's guardrails, given as `--body`. `secret` gives a guardrail a new signing secret.

#### `kaeso mcp-server`

Verbs: `list`, `show`, `create`, `update`, `refresh`, `tools`, `delete`

The organization's MCP servers, given as `--body`. `refresh` reads a server's tools again, and `tools` lists them.

#### `kaeso webhook`

Verbs: `list`, `show`, `create`, `update`, `test`, `secret`, `deliveries`, `delete`

The organization's webhooks. `list`, `show` and `deliveries` work with a sign-in that may view webhooks; the others need a platform key ([only in the console](#only-in-the-console)). `create` takes `--url` and `--events`; `kaeso webhook create --help` names every event. `test` sends a test event, and `deliveries` lists what was sent lately.

#### `kaeso shared-link`

Verbs: `list`, `create`, `update`, `delete`

Links that share usage with people outside the organization. `create` takes `--kind` and prints the link once; to copy its address again, open **Shared links** in the console. `update` takes `--title`, `--audience` and `--show-costs`, or any other field with `--body`, and keeps the address.

#### `kaeso security`

Verbs: `show`, `require-2fa`, `key-lifetime`

The organization's security settings. `require-2fa` takes `true` or `false`, and `key-lifetime` the most days a new API key may live.

#### `kaeso scim`

Verb: `show`

Where SCIM provisioning stands.

### The instance

These commands need an instance admin whose sign-in was granted the instance's rights.

#### `kaeso system show`

Shows the instance's version and the health of its parts.

#### `kaeso system settings`

Verbs: `show`, `update`

The instance's settings: who may create accounts and organizations, the allowed domains, the time zone, how long logs are kept, organization deletion and shared links.

#### `kaeso system user`

Verbs: `list`, `show`, `deactivate`, `reactivate`

The instance's users. `list` takes `--search` and `--state`.

#### `kaeso system org`

Verbs: `list`, `show`, `create`, `rename`, `delete`, `restore`

Every organization of the instance. `create --owner` creates one for someone else.

#### `kaeso system audit`

Options: `--actor`, `--action`, `--from`, `--to`, `--limit`, `--after`

Lists the instance's audit events, newest first.

### Any endpoint

#### `kaeso api <method> <path>`

Options: `--query`, `-q` · `--body` · `--output`, `-o`

Calls any endpoint of the [Platform API](../api/platform-api.md), signed in as you. The method is `get`, `post`, `put`, `patch` or `delete`, and the path is the part after `/platform/v1/`. `--query NAME=VALUE` adds a query parameter and repeats. The command prints a JSON answer as it came, and any other answer unchanged.

```bash
kaeso api get orgs/org_01hw/rights
```

### Only in the console

A sign-in of the command is an agent of your account, and an instance refuses agents for a few things. Do these in the console:

- Creating an organization of your own.
- Creating or rotating a platform key.
- Your own sessions and agents.
- An organization's single sign-on and allowed networks.
- The SCIM token.
- Making instance admins or deleting users of the instance.
- Adding, changing, testing and deleting webhooks, and replacing their signing secret, under **Settings** › your organization › **Webhooks**.
- Adding a provider key that signs in as the gateway's own AWS identity, and replacing its secret, under **Providers**.
- Giving someone the organization role Admin, and changing members, service accounts or roles that hold a right no agent gets, such as `tools.use` of the built-in project roles ([rights](../concepts/rights.md#never-given-to-agents)).

Webhooks also take a [platform key](../api/platform-api.md#authentication): set `KAESO_TOKEN` to it and give the organization's id with `--org`. Without one, `kaeso webhook create`, `update`, `test`, `secret` and `delete` ask the instance nothing; they name the console's page and exit with `5`.

## Local installs

These commands need Docker ([run Kaeso on your machine](local.md)). All but `kaeso up` and `kaeso local` act on the install that `--instance` names, otherwise on the current instance's install, or on the only one.

#### `kaeso up [name]`

Options: `--port`, `--version`, `--no-open`, `--no-use`, `--no-updater`, `--local-servers`

Starts the install with that name, by default `local`, and Docker first when it isn't running. It also starts what is missing, and first clears away containers that an update left behind: it removes one whose service has another, and gives the only one its name back. The data stays. When an update broke off after a newer release than `compose.yaml` names had changed the databases, it goes on with that release, since an older one can't run on them. When you put an older `compose.yaml` back while a newer release runs, it starts the older one, unless a migration lies between the two. The first time, it installs Kaeso first, adds it to your list, makes it the current instance and opens the setup link. `--port` sets the port, by default the first free one from 8080, and `--version` the release, by default the newest stable one. `--no-open` only prints the setup link, `--no-use` keeps the current instance unless your list was empty, and `--no-updater` leaves the updater out. `--local-servers` lets the new install [reach servers on your computer](local.md#reach-servers-on-your-computer); without it, the command asks on a terminal and otherwise leaves that off.

#### `kaeso down`

Stops the install and keeps its data.

#### `kaeso restart [service…]`

Restarts the install, or only the services you name, such as `gateway`, and starts Docker first when it isn't running. When the install goes on with a newer release as `kaeso up` does, every service moves to that release.

#### `kaeso status`

Shows whether the install runs, its address, version and folder, and the state of each service: the worst one when a service has several containers, and `missing` when it has none. When the install runs but isn't healthy, the command prints the same and ends with exit code 10, so a script can tell. A stopped or starting install ends with 0; with `--json`, `state` tells them apart. `left_over` lists containers that an update left behind, and `installing` names the release the updater installs while the install isn't whole. `local_servers` is `on`, `off` or, when `compose.override.yaml` was changed by hand, `by_hand`.

#### `kaeso logs [service…]`

Options: `--follow`, `-f` · `--tail` · `--since` · `--timestamps`, `-t`

Prints what the services logged, by default the last 100 lines of each. `--follow` keeps printing, `--tail` sets the number of lines, and `--since` takes a duration such as `10m` or a timestamp. With `--json`, each line is an object with `service` and `line`. After `kaeso down`, or for a service without a container, there are no logs, and the command ends with exit code 1.

#### `kaeso update`

Options: `--version` · `--yes`, `-y`

Updates the install to the newest stable release, or to the one `--version` names, and starts Docker first when it isn't running. It never moves to an earlier release. `--yes` agrees to a release whose notes list steps by hand; without it, and without a terminal or with `--json`, such an update ends with exit code 11.

#### `kaeso admin <command…>`

Runs a command of the install's `kaeso-instance` binary and passes its arguments on unchanged, so options of `kaeso` go before `admin`. With `--json`, the result has `exit_code`, `stdout` and `stderr`.

#### `kaeso local list`

Alias: `ls`

Lists the installs on this machine with their state, address and version. `*` marks the current instance's install.

With `--json`, `update` names the newest stable release when it is newer than the installed one. The command looks it up on GitHub every six hours at most, or again after five minutes when GitHub didn't answer. It never waits longer than two seconds for it. `local_servers` is what [`kaeso local servers`](#kaeso-local-servers-onoff) shows, or `null` before the first start, which decides it.

#### `kaeso local check`

Shows which Docker is on this machine, whether Kaeso can run in it, and the first free port from 8080. It starts nothing, answers within two seconds, and ends with 0 also when Kaeso can't run. With `--json`, `docker` has `state` (`running`, `stopped`, `missing` or `not_allowed`), `engine`, `version`, `compose`, `memory` and `free`. `found` lists the engines on this machine, and `problems` has a [`reason`](#events), `message` and `hint` for each. `local_servers` says which [servers on your computer](local.md#reach-servers-on-your-computer) a new install could be allowed to reach: `all`, `open` for those that don't listen only on `127.0.0.1`, or `null` in a [rootless Docker](local.md#rootless-docker), whose own settings have to allow it first.

#### `kaeso local servers [on|off]`

Lets the install's custom providers and MCP servers reach every server on your computer, or ends that, and restarts the gateway when the install runs ([reach servers on your computer](local.md#reach-servers-on-your-computer)). Without `on` or `off`, the command shows what is set. With `--json`, `local_servers` is `on`, `off` or `by_hand`, `host` the name to enter in addresses, and `address` the one address allowed.

#### `kaeso local remove [name]`

Alias: `rm` · option: `--yes`, `-y`

Deletes an install with all of its data and takes it off your list. On a terminal, the command asks you to type the install's name; `--yes` skips the question. Without a terminal, or with `--json`, it deletes only with `--yes`. With `--yes`, the name must be the install's own; the name of an instance in your list doesn't count.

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

An access token to use instead of the stored sign-in, or a platform key, which needs the organization's id in `--org`. The command never renews or stores it.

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

`request_id` is the instance's request id when the instance refused the request. `kaeso setup` and `kaeso setup --undo` set up or undo each tool on its own: when some tools fail, standard output still has every tool's outcome, and standard error the failure that sets the exit code ([when a tool's settings can't be changed](setup.md#when-a-tools-settings-cant-be-changed)). While `kaeso login --json` waits, it prints one line on standard error: `{"event":"authorize_url","url":…}`, or with `--device` an event `device_code` with `user_code`, `verification_uri`, `verification_uri_complete` and `expires_in`. `kaeso up --json` and `kaeso update --json` print the events `installing`, `pulling`, `starting` and `updating` the same way, and `starting_docker` with `engine` before they start Docker. A command that waits for the install's updater prints `waiting_for_updater` with `version` and `step` at each step, `removing_left_over` with `containers` before it removes what an update left behind, and `update_set_aside` when it drops an update that nothing works on any more ([update a local install](local.md#update-it)). Any command prints `{"event":"waiting_for_credential_store"}` when the system's credential store takes more than two seconds to answer ([where sign-ins are kept](instance-list.md#where-sign-ins-are-kept)).

### Events

`--events` is for programs that show what `kaeso up`, `down`, `restart`, `update`, `local servers` or `local remove` does. With it, everything goes to standard output, one JSON object per line:

```bash
kaeso --json --events up
```

```json
{"event":"hello","protocol":1,"version":"{{version}}","steps":["docker","release","images","databases","gateway","answer"]}
{"event":"step","step":"images","state":"running","done":734003200,"total":1610612736,"unit":"bytes"}
{"event":"step","step":"images","state":"done"}
{"event":"note","reason":"memory_low","message":"…","hint":"…","details":{"memory":2000000000}}
{"event":"done","data":{"name":"local","state":"running"}}
```

- **`hello`** comes first and names the steps to expect. One that isn't named can still come, and one that isn't needed may not.
- **`step`** tells when a step runs and when it is done. The step that still runs when the command fails is the one that failed. While images download, `done` and `total` count bytes when Docker knows every size, otherwise images.
- **`note`** says something worth knowing that doesn't stop the command.
- **`done`** or **`failed`** comes last. `data` is what `--json` prints without `--events`, and `error` the object above with `reason` and `details`.

Ignore events, steps, reasons and fields you don't know; later versions add some. Name an install by its own name: with `--events`, the name of an instance in your list doesn't count. Only `data` holds the setup link, and no line a password or key. `kaeso up` gives a new link at every start until the first user exists.

The steps are `docker`, `release`, `images`, `settings`, `databases`, `gateway` and `answer`, in this order. `kaeso down` has `stop`, and `kaeso local remove` has `delete`.

> [!IMPORTANT]
> Keep the command's standard input open while it runs. Closing it cancels the command, as Ctrl+C and SIGTERM do. The install stays whole. A cancelled `kaeso up` goes on from there, and an update cancelled before the new release starts changes nothing.

`reason` is a stable name, or `null` when only the message tells what happened. These are about Docker:

| `reason` | Meaning | `details` |
| --- | --- | --- |
| `docker_missing` | Docker isn't installed | |
| `docker_stopped` | Docker isn't running or doesn't answer | `engine`, when the command started one |
| `docker_not_allowed` | Your account may not use Docker | |
| `docker_old` | Docker Engine is older than 28 | `version` |
| `other_docker` | The install's data is in another Docker | `answers`, `holds` |
| `windows_containers` | Docker runs Windows containers instead of Linux containers | |
| `compose_missing` | Docker Compose isn't installed | |
| `compose_old` | Docker Compose is older than 2.24 | `version` |
| `architecture` | Kaeso has no images for this machine | |
| `memory_low` | Docker has less than 4 GB of memory | `memory` |
| `disk_full` | Docker's disk has too little space | `needed`, `free` |

For `other_docker`, `answers` is the Docker that answers now and `holds` the one with the data, each with `engine` and `context`. `holds` is `null` when it isn't known.

These are about the install:

| `reason` | Meaning | `details` |
| --- | --- | --- |
| `name_invalid` | An install can't have this name | |
| `port_taken` | Something else uses the port | `port` |
| `release_unreachable` | The release couldn't be downloaded | |
| `release_unknown` | There is no such release | `version` |
| `image_unreachable` | The images couldn't be downloaded | |
| `did_not_start` | A service didn't become healthy | `service` |
| `no_answer` | The services run, but Kaeso doesn't answer | `url` |
| `steps_by_hand` | The release asks for steps by hand | `version`, `notes` |
| `never_back` | The install is on a newer release | `installed`, `version` |
| `update_running` | The updater is installing a release | `version`, `step` |
| `local_servers_unreachable` | This Docker's containers can't reach this computer | |
| `local_servers_not_in_effect` | The choice is saved, but the gateway may still run with the one before | |
| `cancelled` | The command was cancelled | |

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

---
title: Connect coding tools
nav: Coding tools
description: Point Claude Code, Codex, OpenCode and Gemini CLI at Kaeso with one command, each with a key of its own, and undo it again.
order: 2
---

`kaeso setup` connects the coding tools on your machine to a project in Kaeso. It signs you in, gives each tool a key of its own and writes the tool's settings the way the tool documents them. The console's **API keys** page shows the command for its project under **Connect a coding tool**.

```bash
kaeso setup --instance kaeso.example.com --org org_01jx7n4t2b8k5m3c9q6w0d1f4h --project proj_01jx7n4w8q2c9v5d3h6k1m0r7t
```

## Before you begin

- The `kaeso` command on this computer. It [installs with one line](install.md), without a server or Docker.
- The rights to create your own keys and to send requests in the project (`keys.own.create` and `api.request`), also in the sign-in you approve for `kaeso login`.
- One of the tools: Claude Code, Codex, OpenCode or Gemini CLI.

## Connect your tools

1. Run `kaeso setup` with the instance and the project. Leave out `--org` and `--project` to choose them from a list in the terminal; with one organization or one project, it takes that one.
2. If this machine isn't signed in yet, your browser opens to sign in.
3. The command finds the tools on your machine, by their command or their settings folder, and in a terminal, when it finds more than one, asks which of them to set up (Enter for all). It makes a key for each, writes their settings and names the files it changed.
4. It checks each tool's key with one request in the tool's own format, the way the tool asks for its models, and says how many models the key can call or why the request was refused.
5. Start the tool. Its requests now go through Kaeso.

To connect only some tools, name them: `kaeso setup claude-code codex`. The command takes `claude-code`, `codex`, `opencode` and `gemini-cli`. `--yes` asks nothing: it sets up every tool found, keeps a status line you have unless you add `--chain-status-line`, and needs `--org` and `--project` when there is more than one to choose from. Without a terminal, or with `--json`, the command never asks either.

Running `kaeso setup` again is safe. A tool whose key is still your own active key of the project, can call every model the settings list, and still answers keeps it, and when its settings already say what the command would write, nothing changes and the tool's line says so. `--models` or `--expires`, a key that was archived, expires within a week or that the instance refuses, another project, or another person signed in on the machine make a new key, and the old one is archived. A key isn't replaced because the instance didn't answer the check for a moment. A provider you added to Codex or OpenCode by hand for the same instance is changed in place instead of getting a second one beside it.

When the install gives its model API [a hostname of its own](../self-hosting/domains-and-tls.md#separate-hostname-for-the-model-api), the command still signs you in at the instance's address and writes the model API's into the tools. It knows both as this instance's, so running it again moves tools you set up before and keeps their keys. When the model API's address doesn't answer yet, it changes no tool and says so.

The command also names settings that win over the ones it writes, so the tool would still go elsewhere: in the repository you run it in, Claude Code's `.claude/settings.json` and `.claude/settings.local.json`, Codex's `.codex/config.toml`, OpenCode's `opencode.json` and `.opencode/`, Gemini CLI's `.gemini/settings.json` and any `.env` between there and your home folder, which Gemini CLI reads instead of `~/.gemini/.env`; Claude Code's administrator's settings; a Codex profile with its own `model_provider`; and the variables your shell exports. Settings that pointed a tool at another gateway, such as another `ANTHROPIC_BASE_URL` or a Codex `model_provider`, are replaced and named; `--undo` puts them back.

## What it writes

Each key is called after the tool and the machine, such as "Claude Code · ada-mbp", expires after 90 days, and may call every model you may use in the project. `--expires` takes 1, 7, 30 or 90 days, a date or `never`, and `--models` narrows the key to some models. Archive a key on the **API keys** page to cut a tool off.

| Tool | File | What it gets | Where the key stays |
| --- | --- | --- | --- |
| Claude Code | `~/.claude/settings.json` | `ANTHROPIC_BASE_URL` and `CLAUDE_CODE_ENABLE_GATEWAY_MODEL_DISCOVERY` in `env`, `apiKeyHelper`, `customHeadersHelper` and `statusLine` | Where `kaeso` keeps your sign-ins |
| Codex | `~/.codex/config.toml` | `model_provider = "kaeso"`, a `[model_providers.kaeso]` provider with `auth.command`, and a `model` the key can call when yours isn't one | Where `kaeso` keeps your sign-ins |
| OpenCode | `~/.config/opencode/opencode.json` and `plugin/kaeso-repository.js` beside it | A `kaeso` provider with your models, and a plugin that names your repository | A file only you can read, through `{file:…}` |
| Gemini CLI | `~/.gemini/.env` and `~/.gemini/settings.json` | `GOOGLE_GEMINI_BASE_URL`, `GEMINI_API_KEY` and the API key sign-in | `~/.gemini/.env`, readable only by you |

Claude Code then lists the project's models that the key may call in its `/model` picker. Claude Code and Codex ask `kaeso setup key <tool>` for their key whenever they need it. The command prints the key only to a tool, never to a terminal. The tools' other settings stay as they are; a credential Claude Code or Codex would send instead, such as `ANTHROPIC_API_KEY` in Claude Code's `env`, is taken out. A variable your shell exports wins over these files, so the command names any it finds, such as `ANTHROPIC_API_KEY` or `GEMINI_API_KEY`; remove them from your shell profile. Gemini CLI also reads a `.env` in the folder it starts in before `~/.gemini/.env`.

`CLAUDE_CONFIG_DIR`, `CODEX_HOME`, `XDG_CONFIG_HOME` and `GEMINI_CLI_HOME` move these files as they move them for the tools. On Windows, `~` is your user folder.

The command changes only the settings it sets: comments, the order of settings, indentation, line endings and a byte order mark stay as they were, in `opencode.jsonc` and Gemini CLI's `settings.json` with comments too. OpenCode's `opencode.jsonc` takes the settings when there is one, as OpenCode reads it after `opencode.json`. A settings file that links elsewhere stays a link, and the file it links to takes the change.

`--dry-run` shows only the settings it would add, take out or replace, never the files' other settings, and makes no key. With `--json` it lists each tool's files for an app or a script: `shown` (the path), `creates`, and `sets`, the settings it adds (`null` for a key file); `takes_out` names settings it removes and `replaces` settings that pointed the tool elsewhere, with what they held. Codex's web search under a project's spend budget needs a cap on searches; `--no-web-search` turns it off in Codex's settings.

## When a tool's settings can't be changed

Each tool is set up on its own: a problem with one tool's settings never stops the others. The command leaves such a file exactly as it is, makes no key for that tool, says what is wrong and where:

```text
✗ OpenCode isn't set up: ~/.config/opencode/opencode.json sets provider.kaeso to something other than an object (line 3, column 16), so kaeso leaves it alone.
  Fix it there and run the command again.
```

It leaves a file alone when it isn't valid JSON or TOML, isn't UTF-8 text, holds a setting the command changes as another type than the tool documents, sets that setting twice, is larger than 4 MB, is read-only, is a folder, or links to a file that isn't there, and when a folder on its way is a file. A tool's files are written all or none: when one write fails, the files written before it get back what they held.

`kaeso setup` exits with `0` when every tool it worked on is set up. When one or more couldn't be, it still sets up the others and exits with the [exit code](reference.md#exit-codes) of their failure, or `1` when they failed for different reasons. With `--json`, standard output then still lists every tool, each with an `outcome`: `set_up`, `unchanged` when nothing changed, `planned` for `--dry-run`, `skipped` with a `reason` (`not_found`, `not_chosen`, `stopped`, or `no_repository_settings` with `--repo`), or `failed` with an `error` that names the `file`, `line` and `column`. `--undo` works the same way for each tool, with the outcome `undone`, `failed` or, after Ctrl+C, `skipped`.

Ctrl+C stops with exit code `11` and leaves no unused key behind: a key that is just being made, replaced or undone is archived first, tools already done stay done, and the output names the ones it didn't get to. A second Ctrl+C stops at once; a key that may be left is then named, with the command that archives it.

## Budget in Claude Code's status line

Claude Code shows Kaeso's budget under its prompt, such as `Kaeso · 78 % of today's $50 · resets 00:00`: the budget closest to used up of those that count the tool's key: its own, yours, the project's, or one of the organization's that counts the project, when you may see the organization's limits. Of the [limits of groups](../console/groups.md#limits), it counts those of your own groups that their members share; one each member has apart reports no use to show, and without the right to see the organization's members no group's limit counts. The line turns yellow at 75 % and red at 95 %, and shows nothing when no budget applies or the instance can't be reached. It needs the right to see the project's limits.

Claude Code runs `kaeso setup status --line claude-code` for it, which asks the instance at most every 30 seconds. A status line you already have stays: in a terminal the command asks whether to show Kaeso's part after it, and `--chain-status-line` does so without asking. `--no-status-line` leaves the status line out. `kaeso setup status` lists the budget of every tool set up on this machine.

## Repository and branch

Claude Code and OpenCode also tell Kaeso the repository and branch they work in, so the [request logs](../console/request-logs.md) show which work each request was for. Both run `kaeso setup headers`, which reads the git checkout and prints the address of its `origin` remote without user name, password or token, and the branch; outside a checkout it prints no headers, and the tool's requests go through as before. A branch or address with characters a header can't carry is left out.

- Claude Code runs it through `customHeadersHelper` every five minutes, so the branch follows `git checkout`. Claude Code reads that setting only from your own and the administrator's settings, and a helper you already set up for another gateway stays.
- OpenCode 1 loads the plugin beside its settings, which runs the command at most once a minute and adds the headers only to requests for the `kaeso` provider. OpenCode 2 doesn't load it.
- Codex names its repository itself. Gemini CLI sends neither.

## Settings of a repository

`--repo` writes the settings of the repository you are in instead of your own: `.claude/settings.local.json`, `.codex/config.toml` and `opencode.json`. Gemini CLI has no settings of a repository. The repository's setup gets a key of its own, kept where your own keys are, so it never replaces the key of your settings. The command names any file it writes that git doesn't ignore: those files name paths on your machine, so add them to `.gitignore` before you commit.

## Settings for every account on a machine

`--managed` writes Claude Code's administrator's settings, which every account on the machine reads and can't change. Run it as an administrator, for example with `sudo`:

```bash
sudo kaeso setup --managed --instance kaeso.example.com
```

The file is `/Library/Application Support/ClaudeCode/managed-settings.json` on macOS, `/etc/claude-code/managed-settings.json` on Linux and `C:\Program Files\ClaudeCode\managed-settings.json` on Windows. It names the instance by its address; the command needs no sign-in for it and makes no key. It asks the instance for the address of its model API; when the instance doesn't answer, it writes the instance's own and says so. Each person then runs `kaeso setup claude-code` once for a key of their own.

## Undo it

```bash
kaeso setup --undo
```

`--undo` puts every file back as it was before the first setup, byte for byte, and archives the tools' keys. Archiving needs `account.keys.manage` in kaeso's sign-in, which **Full access** has; without it, undo names each key to archive in the console. Name tools to undo only those. A file that changed after the setup stays as it is; `--force` puts it back anyway. Running `kaeso setup` again, too, leaves a file you changed since it wrote it alone unless you add `--force`. Add `--repo` or `--managed` to undo those settings.

The command keeps its backups beside your [instance list](instance-list.md), in `setup`.

## Next steps

- [API keys](../console/api-keys.md): See, disable and archive the tools' keys.
- [Limits and budgets](../console/limits-and-budgets.md): Give the project or your keys a budget.
- [Commands](reference.md): Every option of `kaeso setup`.

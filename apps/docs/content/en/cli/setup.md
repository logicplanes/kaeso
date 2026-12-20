---
title: Connect coding tools
nav: Coding tools
description: Point Claude Code, Codex, OpenCode and Gemini CLI at Kaeso with one command, each with a key of its own, and undo it again.
order: 2
---

`kaeso setup` connects the coding tools on your machine to a project in Kaeso. It signs you in, gives each tool a key of its own and writes the tool's settings the way the tool documents them. The console's **API keys** page shows the command for its project under **Connect a coding tool**.

```bash
kaeso setup --instance kaeso.example.com --project proj_01jx7n4w8q2c9v5d3h6k1m0r7t
```

## Before you begin

- The `kaeso` command ([install the command](install.md)).
- The right to create your own keys in the project.
- One of the tools: Claude Code, Codex, OpenCode or Gemini CLI.

## Connect your tools

1. Run `kaeso setup` with the instance and the project. Leave out `--org` and `--project` to choose them from a list in the terminal; with one organization or one project, it takes that one.
2. If this machine isn't signed in yet, your browser opens to sign in.
3. The command finds the tools on your machine, makes a key for each, writes their settings and names the files it changed.
4. Start the tool. Its requests now go through Kaeso.

To connect only some tools, name them: `kaeso setup claude-code codex`. The command takes `claude-code`, `codex`, `opencode` and `gemini-cli`.

## What it writes

Each key is called after the tool and the machine, such as "Claude Code · ada-mbp", expires after 90 days, and may call every model you may use in the project. `--expires` takes 1, 7, 30 or 90 days, a date or `never`, and `--models` narrows the key to some models. Archive a key on the **API keys** page to cut a tool off.

| Tool | File | What it gets | Where the key stays |
| --- | --- | --- | --- |
| Claude Code | `~/.claude/settings.json` | `ANTHROPIC_BASE_URL` and `CLAUDE_CODE_ENABLE_GATEWAY_MODEL_DISCOVERY` in `env`, `apiKeyHelper` and `customHeadersHelper` | Where `kaeso` keeps your sign-ins |
| Codex | `~/.codex/config.toml` | `model_provider = "kaeso"` and a `[model_providers.kaeso]` provider with `auth.command` | Where `kaeso` keeps your sign-ins |
| OpenCode | `~/.config/opencode/opencode.json` and `plugin/kaeso-repository.js` beside it | A `kaeso` provider with your models, and a plugin that names your repository | A file only you can read, through `{file:…}` |
| Gemini CLI | `~/.gemini/.env` and `~/.gemini/settings.json` | `GOOGLE_GEMINI_BASE_URL`, `GEMINI_API_KEY` and the API key sign-in | `~/.gemini/.env`, readable only by you |

Claude Code then lists the project's models that the key may call in its `/model` picker. Claude Code and Codex ask `kaeso setup key <tool>` for their key whenever they need it. The command prints the key only to a tool, never to a terminal. The tools' other settings stay as they are; a credential Claude Code or Codex would send instead, such as `ANTHROPIC_API_KEY` in Claude Code's `env`, is taken out.

`CLAUDE_CONFIG_DIR`, `CODEX_HOME`, `XDG_CONFIG_HOME` and `GEMINI_CLI_HOME` move these files as they move them for the tools. On Windows, `~` is your user folder.

`--dry-run` shows what would change and makes no key. Codex's web search under a project's spend budget needs a cap on searches; `--no-web-search` turns it off in Codex's settings.

## Repository and branch

Claude Code and OpenCode also tell Kaeso the repository and branch they work in, so the [request logs](../console/request-logs.md) show which work each request was for. Both run `kaeso setup headers`, which reads the git checkout and prints the address of its `origin` remote without user name, password or token, and the branch; outside a checkout it prints nothing, and the tool's requests go through as before.

- Claude Code runs it through `customHeadersHelper` every five minutes, so the branch follows `git checkout`. Claude Code reads that setting only from your own and the administrator's settings, and a helper you already set up for another gateway stays.
- OpenCode 1 loads the plugin beside its settings, which runs the command at most once a minute and adds the headers only to requests for the `kaeso` provider. OpenCode 2 doesn't load it.
- Codex names its repository itself. Gemini CLI sends neither.

## Settings of a repository

`--repo` writes the settings of the repository you are in instead of your own: `.claude/settings.local.json`, `.codex/config.toml` and `opencode.json`. Gemini CLI has no settings of a repository. The key stays where it would for your own settings.

## Settings for every account on a machine

`--managed` writes Claude Code's administrator's settings, which every account on the machine reads and can't change. Run it as an administrator, for example with `sudo`:

```bash
sudo kaeso setup --managed --instance kaeso.example.com
```

The file is `/Library/Application Support/ClaudeCode/managed-settings.json` on macOS, `/etc/claude-code/managed-settings.json` on Linux and `C:\Program Files\ClaudeCode\managed-settings.json` on Windows. It names the instance by its address. Each person then runs `kaeso setup claude-code` once for a key of their own.

## Undo it

```bash
kaeso setup --undo
```

`--undo` puts every file back as it was before the first setup, byte for byte, and archives the tools' keys. Name tools to undo only those. A file that changed after the setup stays as it is; `--force` puts it back anyway. Add `--repo` or `--managed` to undo those settings.

The command keeps its backups beside your [instance list](instance-list.md), in `setup`.

## Next steps

- [API keys](../console/api-keys.md): See, disable and archive the tools' keys.
- [Limits and budgets](../console/limits-and-budgets.md): Give the project or your keys a budget.
- [Commands](reference.md): Every option of `kaeso setup`.

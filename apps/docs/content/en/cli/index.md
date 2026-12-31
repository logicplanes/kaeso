---
title: Kaeso CLI
nav: Overview
description: Manage every Kaeso instance you use from one command, kaeso, as a person at a terminal or as an agent.
order: 3
---

`kaeso` is one command for every Kaeso instance you use. You add your instances once, sign in to each through your browser, and run commands against any of them. It runs on macOS, Linux and Windows.

```bash
kaeso login kaeso.example.com
kaeso project list
```

## Before you begin

- The address of a Kaeso instance, such as `kaeso.example.com`, and an account there.

## Install the command

Run the line for your system on your own computer. It installs the command alone, which needs no server and no Docker:

```bash tab="macOS and Linux"
curl -fsSL https://kaeso.app/install-cli.sh | sh
```

```powershell tab="Windows"
irm https://kaeso.app/install-cli.ps1 | iex
```

```bash tab="Homebrew"
brew install logicplanes/tap/kaeso
```

`kaeso --version` then prints `kaeso {{version}}`. [Install and update the CLI](install.md) has every download, the Linux packages, `kaeso upgrade` and how to remove the command.

## Sign in to an instance

1. Run `kaeso login` with the instance's address:

   ```bash
   kaeso login kaeso.example.com
   ```

2. Your browser opens the instance's consent page. Sign in there if the console asks you to.
3. Choose what the command may do, and choose **Authorize**.
4. The terminal prints `Signed in to Example (kaeso.example.com) as …`.

![A terminal running kaeso login kaeso.example.com: the command prints the address it opens in the browser, waits, then prints Signed in to Example as Ada Okafor](images/cli-sign-in.webp "A sign-in from start to finish. The long address is the one the command opens in your browser.")

The command checks that Kaeso answers at the address, adds the instance to your list and makes it the current one. It keeps the sign-in in your operating system's credential store ([where sign-ins are kept](instance-list.md#where-sign-ins-are-kept)).

The sign-in is an agent of your account, named Kaeso CLI. It can never do more than you can, and you revoke it under **Settings** › **Account** › **Agents** in the console ([agents](../api/mcp.md)).

You can copy the sign-in command for this instance from **Settings** › **Account** › **Agents**. The CLI calls the Platform API directly. Its entry shows no model, and its commands do not appear in the list of MCP tool calls.

### Sign in without a browser

On a server, in a container or over SSH, sign in with a code instead:

```bash
kaeso login kaeso.example.com --device
```

The command prints a code such as `BCDF-GHJK` and the address `https://kaeso.example.com/device`. Open that address on any device, sign in, enter the code and authorize. The code is valid for 15 minutes.

> [!WARNING]
> Enter a code only when you started the sign-in yourself. A code someone else gives you signs their machine in to your account.

## Use several instances

Add more instances, then switch between them or name one for a single command:

```bash
kaeso instance add staging.kaeso.example.com --name Staging
kaeso instance list
kaeso instance use Staging
kaeso whoami --instance kaeso.example.com
```

`kaeso instance list` marks the current instance with `*`. `--instance` and `KAESO_INSTANCE` take an instance's name, address or id, and work with every command.

![A terminal running kaeso instance list, which marks the instance Example with a star, then kaeso whoami, which prints the account, the instance and the organization](images/cli-instance-list.webp "The star marks the current instance; kaeso whoami says who you are there.")

## Run commands

Commands for an instance's resources read the same everywhere: a resource, then what to do with it.

```bash
kaeso org list
kaeso project list --org Northwind
```

`--org` takes an organization's name or id. You leave it out when you belong to one organization.

![A terminal running kaeso project list, which prints five projects in columns: name, day created and id](images/cli-project-list.webp "kaeso project list: one row per project, with the id other commands take.")

## Use it from scripts and agents

Add `--json` to any command. The result is then one JSON document on standard output, and the command never asks a question:

```bash
kaeso project list --json
```

A failed command prints its error as JSON on standard error. Its exit code says what went wrong, such as `4` when a sign-in is needed ([exit codes](reference.md#exit-codes)).

In CI, give the command an access token in `KAESO_TOKEN` and the instance in `KAESO_INSTANCE`, and it uses neither the credential store nor a browser.

### Let a coding agent use it

An agent that can run commands on your computer, such as Claude Code or Codex, can use `kaeso` once you signed in. Ask it, for example, "Use the kaeso command to show what each model cost yesterday":

```bash
kaeso usage show --by model --from yesterday --to yesterday --json
```

- **It has the rights you gave the command** when you signed in. For an agent that should only read, choose fewer rights on the consent page.
- **Without `--yes`, nothing is deleted or archived** when an agent passes `--json`: the command fails with exit code `2`.
- **Create keys yourself.** `kaeso key create` prints the new key, which would stay in the agent's conversation.

With the [MCP server](../api/mcp.md), an agent has a sign-in of its own with rights of its own, and asks you for one that is missing.

## Next steps

- [Install and update the CLI](install.md): Download the command for your system, update or remove it, and set up completions and the manual.
- [Run Kaeso on your machine](local.md): Install and start a Kaeso of your own with `kaeso up` and Docker.
- [Commands](reference.md): Look up every command, option, environment variable and exit code.
- [Instance list and sign-ins](instance-list.md): See where the list and your sign-ins are kept, and the list's file format.

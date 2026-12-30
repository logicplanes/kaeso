---
title: Coding agents
nav: Overview
description: Connect Claude Code, Codex, Grok Build (formerly Cursor), OpenCode, Gemini CLI and other coding agents to your install.
order: 2
---

Point your coding agent at Kaeso with two settings: the base URL and a Kaeso API key. Its requests then show up in the request logs and count against the key's limits and budgets.

For Claude Code, Codex, OpenCode and Gemini CLI, one command does it for you. `kaeso setup` gives each tool a key of its own and writes its settings, and `kaeso setup --undo` puts them back ([connect coding tools](../cli/setup.md)):

```bash
kaeso setup --instance kaeso.example.com
```

The `kaeso` command runs on your computer and [installs with one line](../cli/install.md), without a server or Docker.

Each tool speaks one API format, and Kaeso translates it for whichever model you choose:

| Tool | Speaks | Base URL |
| --- | --- | --- |
| [Claude Code](claude-code.md) | Anthropic Messages | `https://kaeso.example.com` |
| [Codex](codex.md) | OpenAI Responses | `https://kaeso.example.com/v1` |
| [Grok Build (formerly Cursor) desktop app](grok-build.md#set-up-the-desktop-app) | Chat Completions | `https://kaeso.example.com/v1` |
| [Grok Build TUI](grok-build.md#set-up-the-tui) | Messages, Responses or Chat Completions | `https://kaeso.example.com/v1` |
| [OpenCode](opencode.md) | Chat Completions | `https://kaeso.example.com/v1` |
| [Gemini CLI](gemini-cli.md) | Gemini API | `https://kaeso.example.com` |
| [Qwen Code](other-tools.md#qwen-code) | Chat Completions | `https://kaeso.example.com/v1` |

## Create a key for each tool

Give each person and each tool an [API key](../console/api-keys.md) of its own, so their usage and limits stay apart. The key's project needs every model the tool asks for in its catalogue. `kaeso setup` makes these keys for you, named after the tool and the machine.

## What Kaeso records

Every request names its tool and the tool's version, from its user agent. The request log keeps what the tool says about its work besides, and shows it together ([follow a session](../console/request-logs.md#follow-a-session)):

- **Session, prompt and agent.** Claude Code, Codex and OpenCode name their session, and Claude Code and Codex the user prompt and the agent that sent each request.
- **Repository and branch.** Claude Code and OpenCode send them once `kaeso setup` has set them up, and Codex names its repository. Kaeso keeps a repository as host and path without credentials, and of a local path only the last folder's name.
- **Any other tool** can send the headers `kaeso-session-id`, `kaeso-prompt-id`, `kaeso-agent-id`, `kaeso-parent-agent-id`, `kaeso-agent-type`, `kaeso-request-class`, `kaeso-repository` and `kaeso-branch`. Kaeso never sends them on to the provider.

[Sources](../sources/index.md) also report the sessions of Claude Code, Codex, Gemini CLI and Grok Build.

## Budget warnings

When a [limit or budget](../console/limits-and-budgets.md) refuses a request, the error names the limit and when it resets, in the format the tool speaks. Before that, answers carry the headers each format uses for rate limits, with the numbers of the limit with the fewest left: `anthropic-ratelimit-*` for Anthropic Messages and `x-ratelimit-*` for OpenAI. Only a key with the right to see limits gets them, and spend only with the right to see costs.

What each tool does with them differs: Codex warns as a budget runs low, Claude Code shows Kaeso's budget in the status line `kaeso setup` gives it, and OpenCode shows only the refusal. Each tool's page says what it shows.

## Model lists

The model lists, `GET /v1/models` and the Anthropic and Gemini lists, hold the models the key may call. A retired model is left out unless the project answers its requests with the replacement ([listing models](../api/model-api.md#listing-models)). A tool that fills its model picker from the list offers only models that answer.

## Next steps

- [Claude Code](claude-code.md): Connect Claude Code and see what it shows when a budget runs out.
- [Codex](codex.md): Connect Codex, give other models its editing tool and see its budget warnings.
- [Grok Build](grok-build.md): Connect the Grok Build (formerly Cursor) desktop app and its TUI.
- [OpenCode](opencode.md): Connect OpenCode with your project's models.
- [Gemini CLI](gemini-cli.md): Connect Gemini CLI with a key instead of a Google account.
- [Other tools](other-tools.md): Connect Qwen Code, Aider, Cline and any tool with an OpenAI or Anthropic base URL.
- [Open WebUI](open-webui.md): Connect Open WebUI and count each person's chats as theirs.
- [MCP server](../api/mcp.md): Let a coding tool manage your install, with the rights you choose.

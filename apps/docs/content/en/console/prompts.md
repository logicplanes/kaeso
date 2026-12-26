---
title: Prompts
description: Keep a project's prompts in versions, label the version apps get, and compare how the versions do.
order: 11
---

A project's **Prompts** page keeps the prompts its apps use. Each prompt has numbered versions that never change and labels such as `production` that point at one version each. Apps name a prompt in their requests ([prompts in requests](../api/prompts.md)), so moving a label changes what they get without a deploy.

You need the right **View prompts** to see the page and **Manage prompts** to change prompts. The Viewer role has the first, the Developer and Admin roles both.

## Add a prompt

1. Open the project's **Prompts** page and choose **Create prompt**.
2. Enter a name of lowercase letters, digits and single hyphens, such as `support-reply`. Apps use this name, so it is unique among the project's prompts that aren't archived.
3. Write its first version's messages. System messages come first, then user and assistant messages, and the text may hold variables written as `{{name}}`.
4. Give variables a default if requests may leave them out. A variable without a default needs a value in every request.
5. Optionally, under **Model and settings**, choose a model, a temperature, the most output tokens and a reasoning effort. A request's own settings win over these.
6. Keep **Label it production** on to make it the version apps get, and choose **Create prompt**.

## Add versions and move labels

Open a prompt to see its versions. **Version** chooses the one shown, with its messages, variables, settings and what changed.

- **New version** starts from the version shown and adds the next one. Versions never change, so a change is always a new version. **Label it production** moves `production` to it.
- **Label v3** points a label at the version shown, such as `staging` for a version under test. A label that points elsewhere moves here.
- The button beside a label removes it. Requests that name a removed label are refused.

Requests that name no version get `production`. `latest` always means the newest version and can't be set. Apps that must never change pin a number, such as `support-reply@3`.

A prompt holds up to 1,000 versions and 20 labels, and a project up to 500 prompts.

## Compare versions

**Usage, last 30 days** shows each version that served requests: their number, how many failed, their cost and their mean duration. It also shows the mean of each [feedback score](request-logs.md#score-a-request) the requests got, such as `helpful 0.82 (14)`. Compare a new version's scores with the old one's before you move `production` to it.

The request log names the prompt and version of each request it filled in, and its **Prompt** and **Prompt version** filters find them ([request logs](request-logs.md)).

## Use prompts in MCP clients

Clients connected to the project's MCP portal, such as Claude Code, get each prompt with a `production` label as an MCP prompt: a command that fills in the version's messages, with its variables as arguments. Only people and keys that may view prompts see them ([MCP portal API](../api/mcp-portal.md#prompts)).

## Archive a prompt

**Archive prompt** stops it for good: requests that name it are refused, and its name is free for a new prompt. Its versions and their usage stay readable under **Archived**. The audit log records every change to prompts, versions and labels.

## Next steps

- [Prompts in requests](../api/prompts.md): Name a prompt, a version and its variables in a model request.
- [Request logs](request-logs.md): Find a prompt's requests and score them.
- [Members and roles](members-and-roles.md): Give people the rights to view and manage prompts.

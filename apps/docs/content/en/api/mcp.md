---
title: MCP server
description: Connect coding agents to your install, choose what they may do, and look up the MCP server's tools and sign-in.
order: 16
---

The MCP server lets an agent, such as Claude Code or Codex, manage your install through the Platform API. The agent signs in through your browser, and you choose what it may do. The server answers at `/mcp` on your install's domain.

This server manages Kaeso itself. To give clients the tools of your own MCP servers, such as posting to X, use a project's [MCP portal](mcp-portal.md) at `/mcp/<project id>` instead.

Add it to Claude Code with your install's address:

```bash
claude mcp add --transport http kaeso https://kaeso.example.com/mcp
```

Then run `/mcp` in Claude Code and choose `kaeso` to sign in. Your browser opens the console, which asks what the agent may do. After **Authorize**, the agent's tools are ready. The agent starts with the core tools and finds the rest on its own; see [Toolsets](#toolsets).

## Clients

Each client below signs in with OAuth on its own. It finds Kaeso's sign-in from the server's first answer, registers itself and opens your browser, so you never copy a key.

**Settings** › **Account** › **Agents** in the console shows your install's MCP address next to a button for each of Claude, Grok Build (formerly Cursor) and GitHub Copilot. Each opens the steps for that client, with your install's address filled in: **Add to Claude** and the Claude Code command and plugin, **Add to Grok Build**, and **Add to VS Code** for GitHub Copilot.

### Claude Code

The command above adds the server to the current project. Add `--scope user` to make it available in every project. Claude Code loads tools only when its tool search finds them, so every Kaeso tool costs little there: add the server as `https://kaeso.example.com/mcp?toolsets=all` to list them all. `/mcp` signs in, and signs in again after you revoke the agent. If `/mcp` doesn't list `kaeso` yet, restart Claude Code.

The Kaeso plugin adds Kaeso's skill, which teaches the agent how to use the server's tools. The plugin holds no server, so add the server with the command above as well:

```text
/plugin install kaeso --marketplace logicplanes/kaeso
```

To get each release of the plugin, turn on auto-update for the `kaeso` marketplace under `/plugin` › **Marketplaces**.

### Claude on the web, desktop and mobile, and Cowork

These can't run commands, so add Kaeso as a custom connector. Claude reaches it from Anthropic's servers, so your install's address must start with `https://` and open from any network. An install on `localhost`, a private network or a VPN works only in Claude Code.

Open **Customize** › **Connectors**, choose **Add custom connector**, enter `Kaeso` as the name and your install's MCP address, then choose **Connect** and sign in. Leave **Advanced settings** empty: Kaeso needs no client ID or secret. Or open this link with your install's address percent-encoded after `connectorUrl=`, which fills in the form:

```text
https://claude.ai/customize/connectors?modal=add-custom-connector&connectorName=Kaeso&connectorUrl=https%3A%2F%2Fkaeso.example.com%2Fmcp
```

The console's **Add to Claude** button builds this link with your install's address. The connector works on the web, in the apps and in Cowork with the same Claude account. On a Team or Enterprise plan, an owner adds Kaeso once in the organization's connector settings, and each member then connects it.

A new conversation has the tools. If they're missing, turn on **Kaeso** in the tools menu below the message box. If **Connect** opens nothing, allow pop-ups for claude.ai. The Kaeso plugin in Claude's directory adds the same skill as in Claude Code.

### Codex

Add the server to `~/.codex/config.toml`:

```toml
[mcp_servers.kaeso]
url = "https://kaeso.example.com/mcp"
```

Then sign in from a terminal:

```bash
codex mcp login kaeso
```

Codex sends every listed tool with each model call, so keep the default list and add a toolset you use every day to the address, such as `https://kaeso.example.com/mcp?toolsets=prompts` ([toolsets](#toolsets)).

### Grok Build

Grok Build keeps Cursor's paths: add the server to `.cursor/mcp.json` in a project, or to `~/.cursor/mcp.json` for every project. The Grok Build TUI reads both files too:

```json
{
  "mcpServers": {
    "kaeso": {
      "url": "https://kaeso.example.com/mcp"
    }
  }
}
```

Grok Build lists the server in its MCP settings and asks you to sign in there. You can also install **Kaeso** from the Grok Build Marketplace, which asks for your install's address as `KAESO_URL`.

### VS Code and GitHub Copilot

Add the server to `.vscode/mcp.json` in a project, or choose **Add to VS Code** in the console:

```json
{
  "servers": {
    "kaeso": {
      "type": "http",
      "url": "https://kaeso.example.com/mcp"
    }
  }
}
```

VS Code asks you to sign in when GitHub Copilot first uses the server in agent mode.

### Gemini CLI

Add the server to `~/.gemini/settings.json`:

```json
{
  "mcpServers": {
    "kaeso": {
      "httpUrl": "https://kaeso.example.com/mcp"
    }
  }
}
```

Then run `/mcp auth kaeso` in Gemini CLI. Like Codex, Gemini CLI sends every listed tool with each model call, so keep the default list ([toolsets](#toolsets)).

### OpenCode

Add the server to `opencode.json`:

```json
{
  "$schema": "https://opencode.ai/config.json",
  "mcp": {
    "kaeso": {
      "type": "remote",
      "url": "https://kaeso.example.com/mcp"
    }
  }
}
```

OpenCode signs in the first time it uses the server. To sign in ahead of that, run `opencode mcp auth kaeso`.

### Other clients

Any MCP client that speaks Streamable HTTP and OAuth 2.1 with dynamic client registration connects the same way. A client that searches its tools before it loads them can take `?toolsets=all`; one that sends every tool with each call does better with the default list ([toolsets](#toolsets)).

An agent without MCP that can run commands can use the [`kaeso` command](../cli/index.md#let-a-coding-agent-use-it) instead.

## Sign-in

The agent signs in as a public OAuth client with PKCE. You decide in the console what it may do:

```mermaid
sequenceDiagram
  accTitle: How an agent signs in
  accDescr: The agent finds Kaeso's sign-in, registers and opens your browser. You choose its rights on the consent page, and the agent exchanges the code it gets back for tokens.
  participant Agent
  participant Browser
  participant Kaeso
  Agent->>Kaeso: POST /mcp without a token
  Kaeso-->>Agent: 401 with the resource metadata address
  Agent->>Kaeso: Read the OAuth metadata
  Agent->>Kaeso: POST /oauth/register
  Kaeso-->>Agent: client_id
  Agent->>Browser: Open /oauth/authorize with a PKCE challenge
  Browser->>Kaeso: GET /oauth/authorize
  Kaeso-->>Browser: The console's consent page
  Browser->>Kaeso: You choose rights and authorize
  Kaeso-->>Browser: Back to the agent with a code
  Browser->>Agent: code, state and iss
  Agent->>Kaeso: POST /oauth/token with the code verifier
  Kaeso-->>Agent: Access and refresh tokens
  Agent->>Kaeso: POST /mcp with the access token
```

The consent page is at `https://kaeso.example.com/authorize`, and the console asks you to sign in first if you aren't. It shows:

- The agent's name, as its client registered it.
- The presets **Observer**, **Builder**, **Operator** and **Full access**, with **Builder** chosen, and a short list of what the choice allows. It includes organizations you join later, unless you turn that off.
- That it keeps working until you revoke it.
- **Customize**, which opens a dialog with the agent's name and a tab for each level of rights: **Organizations**, **Instance** and **Account**. Nothing changes until you authorize.
- The account you are signed in as, and the host your browser returns to.

**Authorize** sends your browser back to the agent with a code. **Deny** sends it back with `access_denied`. A sign-in request lasts 15 minutes, and its code 5 minutes.

## Rights

An agent acts for the user who authorized it. On every request, it gets only the rights in all four of these:

1. The rights you gave it.
2. Your own rights now. When you lose a right, your agents lose it at their next request.
3. The organization's agent policy.
4. The instance's agent policy.

The rights you can give come in three levels:

| Level | Rights | Who can give them |
| --- | --- | --- |
| Instance | `instance.*` | Instance admins, within the instance's agent policy. The instance preset is **None**, **Read**, **Configure** or **Admin** |
| Organizations | Organization and project rights from the [rights](../concepts/rights.md#organization-rights) catalogue | Every member, within each organization's agent policy |
| Account | `account.*` | Everyone. `account.view` is always on |

Under **Organizations**, check each organization the agent may act in. **Also orgs I join later** gives the same choice to organizations you join afterwards. Organizations you belong to now and leave unchecked stay closed to it. In each organization, choose its organization rights, and either **All projects**, which includes projects created later, or single projects with rights of their own.

[Agents](../concepts/rights.md#agents) lists what each preset holds, how the levels combine and which rights no agent gets.

### Sensitive rights

The console marks sensitive rights with ⚠. Giving one needs a sign-in within the last 15 minutes and a confirmation in the console. Once given, the agent uses it without a recent sign-in of its own: you confirmed when you gave it.

### Your sign-in

The agent keeps the sign-in you authorized it from. An organization that requires single sign-on or two-factor authentication lets the agent in only if that sign-in met the requirement, as it would your session.

### Missing rights

When a tool needs a right the agent doesn't have, the call fails with `insufficient_rights` and a link for you:

```json wrap
{
  "error": {
    "type": "insufficient_rights",
    "right": "limits.manage",
    "message": "This agent doesn't have `limits.manage`; its user can grant it in the console.",
    "approve_url": "https://kaeso.example.com/settings/account/agents/agt_…?add=limits.manage&org=org_…&project=proj_…"
  }
}
```

The agent asks you to open the link. The console offers exactly that right, in that organization and project, and the same rules apply as on the consent page. Once you approve, Kaeso tells clients that listen for `notifications/tools/list_changed` in protocol `2026-07-28`; other clients list the tools again afterwards.

## Tools

Every Platform API operation an agent can use is a tool, named after its method and route. A collection and its id, such as `projects/{project}`, is one word, and the organization is left out before a project: `GET /platform/v1/orgs/{org}/usage` is `get_org_usage`, and `GET /platform/v1/orgs/{org}/projects/{project}/logs/running` is `get_project_logs_running`. No name is longer than 48 characters, so it fits the 64 that models allow after a client's prefix, such as `mcp__kaeso__` in Claude Code and Codex or `mcp_kaeso_` in Gemini CLI. One more tool, `show_usage_stats`, draws usage as an interactive view; see [Interactive views](#interactive-views).

- **Listing.** `tools/list` shows the tools of the agent's [toolsets](#toolsets) that it can use now, in any of its organizations and projects.
- **Arguments.** A tool takes the operation's path parameters, such as `org` and `project`, its query parameters, and `body` for the request body. Path parameters are required, and Kaeso refuses an argument the tool doesn't have.
- **Schemas.** Each schema in a tool's `inputSchema` has one `type`: a field that may be `null` is an `anyOf` of its type and `null`, and a value that may be any JSON lists every type, so clients that map schemas onto a single-type dialect, such as Gemini's function declarations, take every tool as it is.
- **Results.** A tool answers with the Platform API's JSON as compact text and as `structuredContent`. A tool whose route answers with one JSON object declares its shape as `outputSchema`, which clients check results against and which clients that write code type them with; what the fields mean is in the tool's description, so the schema leaves out descriptions and examples. An answer over 48,000 bytes is cut and comes without `structuredContent`, so it stays in the conversation of clients that move longer results into a file, such as Claude Code; a tool with an `outputSchema` sends it as an error, since its results must carry the whole object. Ask for a smaller page with `limit`.
- **Running requests.** `get_project_logs_running` answers at once with the requests running now, the first event of its stream, instead of waiting for the stream to end. Call it again to look again.
- **Model.** Every tool takes `agent_model`, the model family the agent runs on: `claude`, `gpt`, `gemini`, `gemma`, `grok`, `llama`, `mistral`, `deepseek`, `qwen`, `kimi`, `glm`, `minimax`, `command`, `nova`, `phi`, `granite`, `jamba`, `ernie`, `hunyuan`, `doubao`, `yi`, `nemotron`, `olmo`, `sonar`, `reka` or `unknown`. Kaeso stores it with each call and shows the family's name next to the agent; any other value counts as `unknown`. The console shows a model only when it recognizes the reported family.
- **Hints.** Tools that read are marked `readOnlyHint`, among them `post_project_aliases_trace`, which sends nothing. Tools that delete, archive, rotate, revoke, disable, deactivate, clear or replace something, reset two-factor authentication, schedule an organization's deletion or delete logs are marked `destructiveHint`.
- **Confirmation.** Before a tool marked `destructiveHint` runs, Kaeso asks you through the client, in protocol `2026-07-28` when the client declares `elicitation`: the client shows the agent's name, the tool and the ids it acts on, and the call runs only once you allow it. A declined call changes nothing, and `call_tool` asks the same way. The answer holds only for that call and for 10 minutes. Clients on older protocol versions name their capabilities only in `initialize`, so there `destructiveHint` and the client's own approval prompt stand before such a call.
- **Instructions.** The server tells the agent to list its organizations with `get_me_memberships` first, to call `show_usage_stats` when you ask for a statistic to look at, and how to analyse usage from wide to narrow: the days with usage (`get_org_usage_span`), usage by period or by model, provider, key, member, route or project, whose filters take any group's `key` (`get_org_usage`), requests and latency by minute or hour (`get_org_usage_timeline`), and the single requests behind a spike (`get_project_logs`). It lists only the organizations and projects the agent can open, and so does a member's rights in `get_org_member_rights`.

No agent has a tool for these. Do them in the console:

- Your agents and their rights, and the consent page.
- Your sessions, email address, password, two-factor authentication, recovery codes and links to single sign-on, creating an organization and deleting your account.
- Making someone an instance admin, single sign-on for instance admins, the instance's agent policy, and deleting a user or an organization at once.
- An organization's agent policy, and closing an organization to an agent.
- An organization's single sign-on: its connection, domain checks, group rules and requirement, and the SCIM token.
- Transferring an organization's ownership, and calling a project's tools, which an MCP client does through the project's [portal](mcp-portal.md).
- Adding, changing, testing and deleting webhooks, and replacing their signing secret. A [platform key](platform-api.md#authentication) can do these too.
- Creating or rotating platform keys, creating keys with platform access, and the Playground.

An agent can create API keys that call models only in projects where it holds `api.request`.

## Toolsets

Clients send the description of every listed tool with each model call, so an agent's list starts small: with every Kaeso tool listed, one call costs Codex about 200,000 tokens and Gemini CLI about 300,000. The other tools stay one call away.

- **Core.** Every agent lists the core tools: its organizations and projects, usage, the request log and the requests running now, and a project's models, aliases and keys, together with `show_usage_stats` and the four tools below.
- **Finding the rest.** `search_tools` finds tools by the words in their names, titles and descriptions among every tool the agent may use, listed or not, and `describe_tools` gives their descriptions and arguments. `call_tool` calls any of them by name, with the same rights and the same result as a direct call. The server's instructions ask the agent to search before it decides Kaeso has no tool for something.
- **Turning a toolset on.** `enable_toolsets` adds whole toolsets to the agent's list. They stay on for that agent, in every session of its client, until you revoke it. Clients that follow `notifications/tools/list_changed` show the new tools at once: Kaeso sends it on the response to `enable_toolsets` when the client accepts an event stream, and on `subscriptions/listen` in protocol `2026-07-28`. Other clients show them when they list tools again and reach them through `call_tool` until then.
- **In the address.** Add `?toolsets=` with toolset names, separated by commas, to list them from the start, or `?toolsets=all` for every tool: `https://kaeso.example.com/mcp?toolsets=prompts,evals`. Kaeso leaves out a name it doesn't know.
- **Calls by name.** A client that calls a tool by name, such as a script with an MCP SDK, reaches every tool the agent may use, listed or not.

| Toolset | Tools for |
| --- | --- |
| `core` | Organizations and projects, usage, the request log and the requests running now, and a project's models, aliases and keys; always listed |
| `logs` | How things are right now and what needs somebody, usage split into its largest groups, and the request log in depth: errors, client sessions, exports, tool calls, feedback, log settings and deletions |
| `models` | A project's models and model lines, the prices it pays for them, the model catalogue, deprecations and lifecycle |
| `aliases` | Alias routes: creating, changing, deleting and tracing them |
| `keys` | API keys, service accounts, sources, key policies and platform keys |
| `limits` | Limits and budgets of organizations and projects, and the searches Kaeso caps a web search without a cap at |
| `guardrails` | Guardrails and the projects they check |
| `caching` | The response cache and stored responses |
| `prompts` | The prompt library: prompts, versions, labels and usage |
| `evals` | Datasets and evals |
| `mcp` | MCP servers, their tools, and a project's MCP portal and tool access |
| `members` | Members, invites, groups, roles, rights and agents of organizations and projects |
| `providers` | Provider keys and custom providers |
| `settings` | Organization, project and account settings: security, webhooks, shared links, audit logs, avatars, archiving |
| `instance` | The instance, for instance admins: users, organizations, settings, audit log and updates |

## Interactive views

In a client that supports [MCP Apps](https://modelcontextprotocol.io/extensions/apps/overview), such as Claude on the web and in the desktop app, asking how much you spent this week opens Kaeso's usage view in the conversation, or beside it where the client has a side panel. The view shows the totals for the period, a chart and the top models, providers or keys, with the Kaeso wordmark and **Open in Kaeso**, which opens the same page in the console.

The tool behind it is `show_usage_stats`. Every argument is optional:

| Argument | Values | Default |
| --- | --- | --- |
| `metric` | `requests`, `tokens`, `cost`, `latency` or `errors`: what the chart draws | `requests` |
| `range` | `24h`, `7d` or `30d`, ending now | `7d` |
| `group_by` | `model`, `provider` or `key`: what the breakdown is by | `model` |
| `org` | The organization; needed when you belong to more than one | Your only organization |
| `project` | One project of the organization, instead of all of them | All projects |

- **Data.** The tool reads the same usage as the console's overview: daily usage for 7 and 30 days, and the request log by the hour for 24 hours and for latency. Latency is the 95th percentile of the slowest hour, and the median hour's 50th percentile.
- **Rights.** It needs `usage.org.view` for an organization or `usage.view` for a project, and shows costs only with `costs.org.view` or `costs.view`. Without the right, the call fails with `insufficient_rights` and its approve link, which the view shows with **Approve in Kaeso**.
- **Controls.** Choosing a metric, a period or a breakdown in the view calls the tool again through the client, with the agent's rights. The view is written in English, German or Simplified Chinese, following the client's language, and follows its light or dark theme.
- **Without MCP Apps.** A client that doesn't draw views, such as Claude Code, gets a short summary as text and the same data as `structuredContent`.

The tool links its view with `_meta.ui.resourceUri`, and the view is the resource `ui://kaeso/stats` of type `text/html;profile=mcp-app`, from `resources/read`. The capabilities of `initialize` and `server/discover` declare MCP Apps as the extension `io.modelcontextprotocol/ui`. The view is one HTML document that the gateway ships in its binary: it loads nothing from elsewhere, holds no token and asks for the strictest policy the extension allows, with no outside connections, scripts, styles, fonts, images or frames. Its own `Content-Security-Policy` allows only its one inline script, so nothing can run `eval`. The view renders every value from Kaeso as text.

## Protocol, tokens and policies

Client developers and administrators find the rest in [MCP protocol, tokens and policies](mcp-protocol.md): the transport, versions and errors, the access and refresh tokens and the OAuth endpoints, the policies that limit every agent, what Kaeso records of an agent's calls and changes, and the Platform API routes that manage agents.

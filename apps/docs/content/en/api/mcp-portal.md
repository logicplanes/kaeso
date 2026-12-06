---
title: MCP portal API
description: Call a project's tools and use its prompts over MCP, and look up the portal's sign-in, versions and errors.
order: 18
---

Each project's MCP portal answers at `/mcp/<project id>` on your install's domain. Any MCP client calls it with an API key that has the **Tools** ability, or signs in as a person with OAuth. These examples list the project's tools with the key in `KAESO_API_KEY` and the project's id in `KAESO_PROJECT`:

```bash tab="curl"
curl "https://kaeso.example.com/mcp/$KAESO_PROJECT" \
  -H "Authorization: Bearer $KAESO_API_KEY" \
  -H "Content-Type: application/json" \
  -H "Accept: application/json, text/event-stream" \
  -H "MCP-Protocol-Version: 2025-11-25" \
  -d '{"jsonrpc": "2.0", "id": 1, "method": "tools/list"}'
```

```python tab="Python"
import asyncio
import os

from mcp import ClientSession
from mcp.client.streamable_http import streamablehttp_client

URL = f"https://kaeso.example.com/mcp/{os.environ['KAESO_PROJECT']}"


async def main():
    headers = {"Authorization": f"Bearer {os.environ['KAESO_API_KEY']}"}
    async with streamablehttp_client(URL, headers=headers) as (read, write, _):
        async with ClientSession(read, write) as session:
            await session.initialize()
            listed = await session.list_tools()
            print([tool.name for tool in listed.tools])


asyncio.run(main())
```

```ts tab="TypeScript"
import { Client } from "@modelcontextprotocol/sdk/client/index.js";
import { StreamableHTTPClientTransport } from "@modelcontextprotocol/sdk/client/streamableHttp.js";

const url = new URL(`https://kaeso.example.com/mcp/${process.env.KAESO_PROJECT}`);
const transport = new StreamableHTTPClientTransport(url, {
  requestInit: { headers: { Authorization: `Bearer ${process.env.KAESO_API_KEY}` } },
});
const client = new Client({ name: "my-agent", version: "1.0.0" });
await client.connect(transport);
const { tools } = await client.listTools();
console.log(tools.map((tool) => tool.name));
```

## Sign-in

| Caller | How it signs in |
| --- | --- |
| Your own app or agent | An API key of the project with the **Tools** ability, as `Authorization: Bearer sk-kso-…` |
| A client such as claude.ai, ChatGPT or Grok Build (formerly Cursor) | OAuth as a person: the client finds the sign-in from the portal's first answer, and the person allows it on the consent page |

A request without a working sign-in gets 401 with `WWW-Authenticate: Bearer resource_metadata="…"`. The metadata at `/.well-known/oauth-protected-resource/mcp/<project id>` names Kaeso as the authorization server and the scope `tools`. Clients identify themselves with a client ID metadata document or register themselves. Their tokens work only at the portal they were issued for, and **Disconnect** under **Tools** ends them at once.

Either way, a call runs as a person or a service account: the key's owner, or the person who allowed the client. They need `tools.use` in the project, and their tool access decides which tools they see ([tools](../console/tools.md#choose-who-may-call-which-tool)). Both work only from inside the organization's and the project's [allowed networks](../console/api-keys.md#allowed-networks), and a key also from inside its own; from elsewhere the portal answers 403 `permission_denied` with the caller's address.

## Versions and methods

The portal speaks MCP over Streamable HTTP in the versions `2025-03-26`, `2025-06-18`, `2025-11-25` and `2026-07-28`. Version `2026-07-28` is stateless: send `MCP-Protocol-Version`, `Mcp-Method` and, for `tools/call`, `resources/read` and `prompts/get`, `Mcp-Name` on every request, and put the version in `_meta`, as on the [MCP server](mcp-protocol.md#protocol). `server/discover` lists the versions the portal speaks. Older versions start with `initialize`, and a request without the header is read as `2025-03-26`.

| Method | What it does |
| --- | --- |
| `server/discover` | The portal's versions, capabilities and server info |
| `initialize`, `ping` | The handshake of versions before `2026-07-28`, and a liveness check |
| `tools/list` | The tools you may call. Names are the server's handle, two underscores and the tool's name, such as `x__create_post` |
| `tools/call` | Calls one tool with its `arguments`. A server's streamed answer passes through as events |
| `resources/list`, `resources/read` | The [MCP Apps views](#mcp-apps-views) of the tools you may call and the [servers' resources](#servers-prompts-and-resources), and one of them |
| `resources/templates/list` | The servers' resource templates |
| `prompts/list`, `prompts/get` | The project's [prompts](#prompts) and the servers' own, and one filled in with its arguments |

Notifications get 202 and no body. Other methods get `-32601`, with HTTP 404 in version `2026-07-28`. A header that is missing or doesn't match the request gets HTTP 400 with `-32020`, and a version the portal doesn't speak `-32022`.

## MCP Apps views

A server built with [MCP Apps](https://modelcontextprotocol.io/extensions/apps/overview) names an interactive view for some of its tools, which clients such as Claude show in the conversation. The portal passes these views on, so they work through Kaeso as they do with the server itself:

- Kaeso tells the server, when it signs in and when it lists the tools, that its clients can show views (the `io.modelcontextprotocol/ui` extension), so servers that list views only to such clients list them to the portal.
- A tool's `_meta` reaches the client as the server listed it, with the view's `ui://` address under the server's handle, the way tool names get it: the server `x`'s `ui://board/today` is `ui://x/board/today`. `resources/list` lists the views of the tools you may call, and `resources/read` fetches one from the server with Kaeso's sign-in and passes on its HTML and its `_meta`, among them the view's content security policy, unchanged. A view of a tool you may not call, or that is off or held for review, is unknown: `-32002`, or `-32602` in version `2026-07-28`, as on the [MCP server](mcp-protocol.md#errors).
- A view calls its server's tools by the server's own names. When only one server with views has a tool of that name, the portal takes the name as that tool, and the call goes through the same checks, limits and logs as any other.

A view's HTML comes from the server each time a client reads it, and the review of a changed tool covers its definition, not its view.

## Prompts

The portal offers the project's own [prompts](../console/prompts.md) as MCP prompts, which clients such as Claude Code offer as commands. It lists a prompt that isn't archived and has a `production` label, to a caller with `prompts.view` in the project. For anyone else the list is empty and every name unknown.

- **Arguments.** Each variable of the `production` version is an argument. One without a default is required; the description of another names its default.
- **Messages.** `prompts/get` fills in the arguments as a request's `kaeso-prompt-variables` would, and answers with the version's messages. MCP prompts hold only user and assistant messages, so system messages come as user messages, in their place.
- **Versions.** Moving `production` changes what the next `prompts/get` gets. The version's model and settings stay out: the client sends the messages to its own model.
- **Errors.** An unknown name, a missing or unknown argument, or a value that isn't a string gets `-32602` with what to change.

## Servers' prompts and resources

The portal also passes on the prompts and resources of the project's MCP servers, to a caller who may call one of a server's tools that is on: the same switches and tool access decide them as its tools. Kaeso asks each server as the caller, with the server's shared sign-in or the caller's own, and leaves out a server that doesn't answer a list within 10 seconds.

- **Prompts.** A server's prompt is named like its tools, with the handle in front: the server `x`'s `draft_post` is `x__draft_post`, listed after the project's own prompts. `prompts/get` passes the arguments to the server and gives back its answer, and its refusal, unchanged. When a project prompt has the same name, `prompts/get` gets the project's.
- **Resources.** A resource's URI gets the server's handle after its scheme, as a view's does: the server `x`'s `file:///notes/today.md` is `file://x//notes/today.md`, and its template `notes://topics/{topic}` is `notes://x/topics/{topic}`. `resources/read` reads the server's own URI and gives every URI of the answer back under the portal's name. A server's `ui://` resources are MCP Apps views and come only as the views of the tools you may call.
- **Not logged or reviewed.** These answers aren't in the request log, and the review of a changed tool doesn't cover them: like a view's HTML, they come from the server each time a client asks.

## Errors

| What happened | What the client gets | Logged as |
| --- | --- | --- |
| No such tool in the portal | JSON-RPC error `-32602` that says to list the tools again | Not logged |
| The tool is off, or your tool access leaves it out | JSON-RPC error `-32602` that says what to do | `tool_off`, `denied` |
| The tool waits for an admin's review | JSON-RPC error `-32602` | `tool_changed` |
| A tool call rate is reached | HTTP 429 with `Retry-After` and JSON-RPC error `-32000` | `limited` |
| Kaeso can't sign in to the server, or can't reach it | A tool result with `isError: true` and Kaeso's message | `upstream_auth`, `upstream_unreachable` |
| The server answers too late, too much, or with an HTTP or protocol error | A tool result with `isError: true` and Kaeso's message | `timeout`, `too_large`, `upstream_error` |
| The tool itself fails | The server's own result with `isError: true`, unchanged | `upstream_error` |

The portal waits `mcp_portal.call_timeout` for an answer, 60 seconds by default, and passes on at most `mcp_portal.response_limit`, 4 MiB by default ([configuration](../self-hosting/configuration.md)). Every call appears in [request logs](../console/request-logs.md) under **Tools**.

## Next steps

- [MCP portal](../concepts/mcp-portal.md): Learn how servers, projects, connections and reviews fit together.
- [Tools](../console/tools.md): Turn tools on and connect clients in the console.
- [MCP server](mcp.md): Manage your install itself from a coding agent.

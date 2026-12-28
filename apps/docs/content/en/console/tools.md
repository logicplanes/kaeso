---
title: Tools
description: Choose the MCP tools a project's portal offers, decide who may call them, and connect clients.
order: 16
---

**Tools** in a project chooses which MCP servers and tools its portal offers, and connects clients such as claude.ai to it. You need `tools.view` to see the page, `tools.manage` to change it and `tools.use` to call tools ([MCP portal](../concepts/mcp-portal.md) explains the parts).

## Turn tools on

1. Open the project's **Tools** page. The **Tools** tab lists each server's tools under the server: what a tool does, in the first sentence of its server's description, its name, its calls in the last 7 days and its switch. Press a server's line to fold its tools away; with 40 tools or more, servers start folded, except those that need something or the only one. Kaeso remembers in your browser which ones you fold.
2. Find a tool by searching its full name, title or description, or filter by **Server**, **State** and **Effect**. The list marks tools that are **Destructive**, which can delete or overwrite things. What a tool does is what its server claims, not a guarantee.
3. Turn a tool on with its switch, and the portal offers it at once. For every tool of a server, open the count at the end of the server's line, such as **11 of 14 on**, and choose **Turn all on** or **Turn all off**; **Undo** in the message puts back what was on before.

A server that needs something says so on its line: **Signed out**, **Unreachable**, or how many tools wait for review. If you may manage MCP servers, that leads to the server under [Organization MCP servers](mcp-servers.md). A tool that **Waits for review** isn't offered: its switch is grey until an admin [reviews its new definition](mcp-servers.md#review-a-changed-tool), then it goes back to what it was. If you may review it, the words lead there. **Turn all off** turns it off for good.

Choose a tool to see:

- its full name for clients, with a button to copy it;
- **What it takes**: each parameter with its type, whether it's required or its default, and what it means. Where the input schema doesn't say, the meaning comes from the parameter list in the server's description. **Input schema** holds the JSON;
- **What the server claims**, each hint with what it means. When a server doesn't say whether a tool changes or deletes anything, neither does Kaeso;
- its calls, with **See its calls**, which opens [request logs](request-logs.md) filtered to it;
- the server's **Whole description**.

## Use a server

The **Servers** tab lists the servers the project uses, with their connection, their calls in the last 7 days and how many of their tools are on; choose one to see its tools. **Sort** orders them by **Name**, **Tools on**, **Calls in 7 days** or **Last used**.

- **Use a server** adds one of the organization's servers. Its tools start off. You also need `mcp_servers.view`.
- **Stop using** takes the server's tools out of the portal. Using it again starts with every tool off.

## Connect a client

The **Connect** tab shows the portal address, such as `https://kaeso.example.com/mcp/proj_…`, with a copy button.

1. Choose **Add** beside the client: Claude, ChatGPT, Grok Build (formerly Cursor) or GitHub Copilot. The dialog shows that client's steps with the address filled in.
2. Add the address in the client. The client opens your browser, where you sign in to Kaeso.
3. Check what the client asks for, then choose **Connect**. The consent page names each server with how many of its tools the client can call, opens to the tools' names, and lists the servers where you still need to connect your own account.

**Connected clients** lists every client someone connected, who connected it, where it receives its sign-ins, and when it was connected and last used. **Disconnect** ends its tokens at once.

Your own agent calls the portal with an API key that has the **Tools** ability. Turn it on when you [create a key](api-keys.md#create-a-key).

## Choose who may call which tool

Every member, service account and key may call every tool the project offers, as long as they have `tools.use`. To narrow it, open the member, the service account or the key and edit its **Tools** section: turn off **Every tool the project offers** and choose the tools. A key's tools are always within its owner's.

## Next steps

- [Organization MCP servers](mcp-servers.md): Add servers, sign in to them and review changed tools.
- [MCP portal API](../api/mcp-portal.md): Look up the portal's sign-in, versions and errors.
- [Limits and budgets](limits-and-budgets.md): Cap tool calls per minute for a project, a member or a key.

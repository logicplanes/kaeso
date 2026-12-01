# Kaeso plugin for Claude

Adds the Kaeso skill, which teaches Claude to work with a self-hosted [Kaeso](https://kaeso.app) AI gateway through the tools of its MCP server: organizations, projects, API keys, models, aliases and their routes, provider keys, limits, usage, costs and request logs. It tells Claude which tool answers which question, to read before it changes anything, and to confirm before it deletes, archives or revokes.

The plugin holds only this skill. It declares no MCP server, asks for no settings, runs nothing and sends nothing anywhere. The skill applies in conversations that already have your Kaeso install's tools; without them, Claude says it can't reach your install instead of guessing.

Kaeso's tools act only with the rights you granted them in Kaeso. A call that needs more returns a link where you can approve that right.

Ask, for example:

- How much did each model cost us this week?
- Which model was slowest yesterday, and which requests made it slow?
- Give our `chat` alias a fallback model for when its first model fails.

In Claude Code, you can also install the plugin from this repository's marketplace:

```text
/plugin install kaeso --marketplace logicplanes/kaeso
```

The [MCP server documentation](https://docs.kaeso.app/api/mcp) describes Kaeso's tools, sign-in and rights.

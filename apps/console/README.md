# Kaeso console

The web console for the Kaeso gateway: people set up an install, sign in, and manage organizations, projects, members, single sign-on, API keys, provider keys, models, alias routes, limits, guardrails, webhooks and MCP servers, try models of every kind in the playground, keep versioned prompts, datasets and evals, and read analytics, request logs and the requests running now. It is a static React app served on the same domain as the gateway, talks only to the Platform API, and is drawn with [`@logicplanes/kaeso-ui`](../../packages/ui) in English, German and Simplified Chinese. To run it from source, follow [Local setup](https://docs.kaeso.app/development/local-setup); how it is built is in [Architecture › Console](https://docs.kaeso.app/development/architecture/console), and the rules for changing it are in [AGENTS.md](AGENTS.md).

## License

MIT. The Kaeso name and logo are not covered by the license.

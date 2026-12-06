---
title: API
description: Call models from your apps and manage your install over HTTP.
order: 5
---

Every install serves two APIs on its domain. Apps call models through the model API at `/v1`, `/v1beta` and `/v2` with an API key, and scripts manage the install through the Platform API at `/platform/v1`. Agents reach the Platform API through the MCP server at `/mcp`, and clients call a project's tools through its MCP portal at `/mcp/<project id>`. [APIs by provider](../concepts/provider-apis.md) shows which providers each model API reaches.

## Next steps

- [Model API](model-api.md): Call models with the OpenAI, Anthropic and Google Gen AI SDKs, and look up endpoints, headers and model names.
- [Costs, headers and feedback](replies.md): See what Kaeso adds to every reply, its cost and headers, and send feedback scores.
- [Realtime sessions](realtime.md): Talk to OpenAI's realtime models over a WebSocket, with limits, logs and costs.
- [Prompts in requests](prompts.md): Fill a prompt from the project's library into any model request by its name.
- [Images API](images.md): Generate and edit images with OpenAI's Images API on every provider that makes images.
- [Audio API](audio.md): Make speech and transcribe or translate audio with OpenAI's audio API on every provider that offers it.
- [Videos API](videos.md): Make videos with OpenAI's Videos API on every provider that makes video.
- [Batches API](batches.md): Run many requests at a lower price with OpenAI's Batch and Files APIs.
- [Message Batches API](message-batches.md): Run many Messages requests at half price with Anthropic's Message Batches API.
- [Decisions API](decisions.md): Ask decision models typed questions in OpenAI's, TypeSafe's or Gemini's decision format.
- [Rerank API](rerank.md): Order documents by how well they answer a query with Cohere's rerank format.
- [ElevenLabs API](elevenlabs.md): Call ElevenLabs speech, sound, music and transcription with the official ElevenLabs SDKs.
- [Errors](errors.md): Read what a failed model request returns in each format, and why it failed.
- [Platform API](platform-api.md): Look up authentication, conventions, errors and routes for managing an install.
- [Automate with the Platform API](automation.md): Set up a project, a model and an app's key from a script.
- [MCP server](mcp.md): Connect coding agents, choose what they may do, and look up their tools and sign-in.
- [MCP protocol, tokens and policies](mcp-protocol.md): Look up the MCP server's protocol, errors, tokens and OAuth endpoints, and the policies that limit agents.
- [MCP portal API](mcp-portal.md): Call a project's tools over MCP, and look up the portal's sign-in, versions and errors.
- [SCIM provisioning](scim.md): Let your identity provider add and remove members through SCIM 2.0.

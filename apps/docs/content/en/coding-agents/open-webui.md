---
title: Open WebUI
description: Connect Open WebUI to your install, and count each person's chats as theirs.
order: 7
---

Open WebUI reaches Kaeso as an OpenAI endpoint, with one key for everyone or with each person's own sign-in.

## Connect Open WebUI

Set `OPENAI_API_BASE_URL=https://kaeso.example.com/v1` and `OPENAI_API_KEY` ([Open WebUI settings](https://docs.openwebui.com/reference/env-configuration)).

For its document search through Kaeso, also set `RAG_EMBEDDING_ENGINE=openai`, `RAG_OPENAI_API_BASE_URL=https://kaeso.example.com/v1` and `RAG_OPENAI_API_KEY`; it doesn't take the chat connection's. Name an embeddings model of the project in `RAG_EMBEDDING_MODEL`.

## Count each person's chats as theirs

With one key, every chat in Open WebUI counts as the key owner's. Open WebUI can instead send each person's access token from their sign-in, and Kaeso then logs, limits and bills every request as that member's. Kaeso checks the token's signature, issuer, audience and lifetime itself, with no call to your provider per request. Both apps must sign people in through the organization's OIDC provider.

1. In Kaeso, open the project's **API keys**, choose **Identity provider tokens**, then **Add token entry**. Enter a name such as `open-webui` and the audience your provider puts in access tokens for Kaeso. Limits and model restrictions on the entry hold for all of Open WebUI, on top of each member's own.
2. In Open WebUI, set the connection's authentication to **OAuth** and add the `x-kaeso-project` header with the project ID the entry shows, in its [connection settings](https://docs.openwebui.com/getting-started/quick-start/connect-a-provider/starting-with-openai-compatible/) or in the environment:

```dotenv
OPENAI_API_BASE_URL=https://kaeso.example.com/v1
OPENAI_API_KEY=
OPENAI_API_CONFIGS={"0":{"enable":true,"auth_type":"system_oauth","headers":{"x-kaeso-project":"<project-id>"}}}
OAUTH_SCOPES=openid email profile offline_access <kaeso-api-scope>
BYPASS_MODEL_ACCESS_CONTROL=true
```

3. Everyone signs in to Kaeso through SSO once, so Kaeso knows whose token it is, and needs **Call models** in the project. Kaeso refuses a person who leaves the project or the organization at once, even while their token is still valid. Someone your provider disables keeps their current token until it expires, unless SCIM removes them from Kaeso.

Open WebUI shows a connection's models only to its admins until they share them. Kaeso checks every request with the person's own rights, so `BYPASS_MODEL_ACCESS_CONTROL=true` leaves that to Kaeso. Everyone then sees the models, and Kaeso answers only what the project, their membership and the entry allow. Titles, tags and follow-up suggestions use the same token and count towards that person; a cheaper **Task Model** in Open WebUI keeps them inexpensive.

A token calls model lists, Chat Completions, embeddings, images and the Responses API. Kaeso keeps no responses at the provider for it: leave `store` out or set it to false, as Open WebUI does. The Platform API, the MCP portal and stored jobs such as batches take Kaeso API keys only.

Ask for `offline_access` where your provider needs it for refresh tokens; without one, people sign in again when their token expires. Open WebUI renews a token within five minutes of its expiry, so a token lifetime of 15 minutes or more avoids a renewal on every request. When your provider can't be reached, Kaeso still accepts tokens signed with keys it fetched in the past hour.

An entry accepts every valid token with its audience from a member who may call models. Narrow that to the app you mean:

- **Client IDs:** In the entry, list the client IDs of the apps that may send tokens, such as Open WebUI's. Kaeso compares them with the token's `azp`, `appid`, `client_id` or `cid` claim and refuses a token issued to any other app, or one that names no app.
- **Allowed networks:** In the entry's sheet, list the networks tokens may come from, such as the address of Open WebUI's server. A token a browser or another machine sends is then refused. The list sits inside the project's and the organization's [allowed networks](../console/api-keys.md#allowed-networks).
- **An audience of Kaeso's own:** Some audiences are in the tokens of every app, such as Keycloak's `account`, Okta's `api://default` or the issuer's own URL. Kaeso takes one of these only together with client IDs.

Kaeso answers a token it can't verify with one message for every cause. A valid token learns whether the member lacks access, the app isn't listed or the address isn't allowed, so the person knows whom to ask.

Access tokens must carry the audience of the entry and the same `sub` as the person's sign-in to Kaeso:

- **Microsoft Entra ID** gives each person a different `sub` for each app registration. On the app registration Kaeso signs in with, choose **Expose an API**, add a scope such as `access_as_user` and set `requestedAccessTokenVersion` to 2 in the manifest (`accessTokenAcceptedVersion` in older manifests). Give Open WebUI's app registration that permission, put `api://<kaeso-client-id>/access_as_user` in `OAUTH_SCOPES`, and use Kaeso's application (client) ID as the entry's audience.
- **Keycloak:** Add an **Audience** mapper with the entry's audience to a client scope of Open WebUI's client, and request that scope.
- **Auth0:** Create an API whose identifier is the entry's audience, and set `OAUTH_AUDIENCE` in Open WebUI to it.
- **Okta** puts the login name in the `sub` of an access token and the user ID in that of an ID token, so its tokens don't match a Kaeso account.
- Google issues access tokens Kaeso can't check, and organizations that sign in through SAML have no OIDC issuer, so neither works with token entries.

## Next steps

- [API keys](../console/api-keys.md): Limit Open WebUI's key to the models it needs, or give it an expiry date.
- [Limits and budgets](../console/limits-and-budgets.md): Cap how many tokens or how much money each person can spend.

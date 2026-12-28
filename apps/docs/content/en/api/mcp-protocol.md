---
title: MCP protocol, tokens and policies
description: The MCP server's protocol and errors, its tokens and OAuth endpoints, the policies that limit agents, and what Kaeso records.
order: 17
---

This page is the reference for building an MCP client against Kaeso and for governing agents: how the server speaks MCP, the errors it answers with, its tokens and OAuth endpoints, the two policies that limit every agent, what Kaeso records of an agent's work, and the routes the console manages agents with. Connecting a client, signing in and choosing rights are in [MCP server](mcp.md).

## Protocol

- **Address.** `POST https://kaeso.example.com/mcp`.
- **Transport.** Streamable HTTP with one JSON-RPC message per request, answered with JSON. `enable_toolsets` answers with an event stream that carries `notifications/tools/list_changed` first, when it changed the list and the client accepts `text/event-stream`. In `2026-07-28`, `subscriptions/listen` answers with a stream of `notifications/tools/list_changed` for the agent, which ends after 30 minutes. `GET` and `DELETE` get 405 with `Allow: POST`.
- **Protocol versions.** `2026-07-28`, `2025-11-25`, `2025-06-18` and `2025-03-26`. Version `2026-07-28` is stateless: send `MCP-Protocol-Version`, `Mcp-Method` and, for `tools/call` and `resources/read`, `Mcp-Name` on every request, and put the version in `_meta`. Older versions start with `initialize`, which gets the client's version when Kaeso speaks it, otherwise `2025-11-25`. In `2026-07-28`, every result names the server in `_meta` as `io.modelcontextprotocol/serverInfo`.
- **Methods.** `server/discover`, `initialize`, `ping`, `tools/list`, `tools/call`, `resources/list`, `resources/templates/list`, `resources/read` and, in `2026-07-28`, `subscriptions/listen`. Notifications get 202.
- **Authentication.** `Authorization: Bearer kso_at_…`.
- **`Origin`.** Optional. When sent, it must be your install's origin or one of `KAESO_CORS_ALLOWED_ORIGINS`.
- **Body.** At most `KAESO_BODY_LIMITS_PLATFORM_API`, 1 MiB by default.

## Errors

| Status | When |
| --- | --- |
| 400 | The body isn't JSON (`-32700`) or holds a batch (`-32600`), `MCP-Protocol-Version` names a version Kaeso doesn't speak (`-32022`, with the versions it speaks in `data.supported`), or a header doesn't match the request (`-32020`). |
| 404 | An unknown method in version `2026-07-28` (`-32601`). |
| 401 | No token, or one that ended. `WWW-Authenticate` carries `Bearer resource_metadata="https://kaeso.example.com/.well-known/oauth-protected-resource/mcp"`, with `error="invalid_token"` for an ended token. |
| 403 | The install doesn't allow agents, or `Origin` names another site. |
| 405 | `GET` or `DELETE` on `/mcp`. |
| 413 | The body is too large. |
| 429 | Too many unknown tokens came from your address ([API key throttling](../self-hosting/configuration.md#api-key-throttling)). `Retry-After` says when to try again. |
| 503 | Kaeso can't reach its database. |

In older versions an unknown method gets the JSON-RPC error `-32601` with status 200, and an unknown tool `-32602`. An unknown resource gets `-32002`, or `-32602` in version `2026-07-28`. A tool call that fails answers 200 with `isError: true` and the text `<type>: <message>`. The type is the Platform API's [error type](platform-api.md#errors), or `insufficient_rights` for a [missing right](mcp.md#missing-rights).

## Tokens

| Token | Starts with | Lasts |
| --- | --- | --- |
| Access token | `kso_at_` | 1 hour |
| Refresh token | `kso_rt_` | Until the agent is revoked or goes 90 days unused. Every use replaces it with a new one |
| Authorization code | `kso_ac_` | 5 minutes, and one use |

Using a refresh token or a code a second time ends that whole sign-in, because one of them must have leaked. Every token from it stops working, and the agent has to be connected again.

An agent keeps working until you revoke it, or until it goes 90 days without a request. Deactivating its user stops it too, and so does turning agents off for the install. Whatever ends every session of its user revokes it as well: resetting the password or two-factor authentication, or an instance admin ending the sessions. So does whatever ends the session it was approved in because that sign-in no longer counts: replacing or disconnecting the identity provider that signed it in, unlinking the account from that provider, removing the account from that provider's organization through SCIM, or requiring single sign-on for the account when it was approved after a password or a sign-in link. Clients connected to a project's portal end the same way.

## OAuth endpoints

Kaeso is its own authorization server. Its issuer is the install's public URL, such as `https://kaeso.example.com` ([`KAESO_PUBLIC_URL`](../self-hosting/configuration.md#listening)).

- `GET /.well-known/oauth-protected-resource/mcp`: The resource metadata: the `/mcp` address, Kaeso as its authorization server and the scope `kaeso`. Also at `/.well-known/oauth-protected-resource`.
- `GET /.well-known/oauth-protected-resource/mcp/{project}`: A project's MCP portal as its own resource, `/mcp/proj_…`, with the scope `tools`.
- `GET /.well-known/oauth-authorization-server`: The authorization server metadata: the endpoints below, `S256` as the only PKCE method, public clients only (`none`), client ID metadata documents, and `iss` in every redirect (RFC 9207).
- `POST /oauth/register`: Registers a client (RFC 7591) with 1 to 10 redirect URIs and answers with its `client_id` (`cli_…`). A redirect URI uses HTTPS, a loopback address on any port, or a private-use scheme.
- `GET /oauth/authorize`: Takes `response_type=code`, `client_id`, `redirect_uri`, `state` and `code_challenge` with `code_challenge_method=S256`. `resource`, when sent, is the `/mcp` address with `scope` `kaeso`, or a project's portal with `scope` `tools`, and `state` holds at most 2,000 characters. A request it refuses goes back with `error` to a loopback or private-use redirect URI once someone has authorized an agent of that client. Before that, and with an HTTPS redirect URI, the console shows the error instead.
- `POST /oauth/token`: Form-encoded. `grant_type=authorization_code` with `code`, `client_id`, `code_verifier` and, as OAuth 2.0 asks, `redirect_uri`, which must then be the authorized one (OAuth 2.1 clients leave it out); or `grant_type=refresh_token` with `refresh_token` and `client_id`; or `grant_type=urn:ietf:params:oauth:grant-type:device_code` with `device_code` and `client_id`.
- `POST /oauth/device_authorization`: Form-encoded `client_id` and, when wanted, `scope` and `resource` (RFC 8628), for agents without a browser such as the [Kaeso CLI](../cli/index.md). It answers with a `device_code`, a `user_code` of eight letters such as `BCDF-GHJK`, the console's `/device` page as `verification_uri`, `expires_in` of 900 seconds and an `interval` of 5 seconds. You enter the code at `/device` and reach the consent page. Until you decide, the token endpoint answers `authorization_pending`, or `slow_down` to a client that asks more often than the interval; then it answers with the tokens once, or with `access_denied`. An ended code gets `expired_token`.
- `POST /oauth/revoke`: Form-encoded `token`. Ends the sign-in the token belongs to, and answers 200 for a token it doesn't know.

A loopback redirect URI may change its port at every sign-in, as RFC 8252 allows. Its host and path must stay as registered.

Instead of registering, a client may use the HTTPS address of its client ID metadata document as its `client_id`, as claude.ai does. Kaeso fetches the document, at most 5 KiB, only from a public address, whatever networks `mcp_servers.allowed_networks` opens, and keeps it for 10 minutes. The document must name that address as its `client_id`, list its redirect URIs and ask for no client authentication; the consent page shows the host it comes from.

An agent keeps its `client_id` across restarts, but Kaeso deletes registrations that never led to a sign-in, and a new database has none. When an agent signs in with a `client_id` Kaeso doesn't know and a loopback redirect URI, Kaeso registers it again under that id as "MCP client", and the sign-in goes on. You can rename it on the consent page. For any other redirect URI, the console says it doesn't know the agent.

Anyone can register a client and open a sign-in, so Kaeso limits both. Each address may register 20 clients an hour, and open 30 sign-ins and send 120 token and 30 revocation requests every 15 minutes. Questions about a device code count apart, up to 900 every 15 minutes, and each account may enter 10 device codes every 15 minutes. Beyond that, the endpoint answers 429 with `temporarily_unavailable` and `Retry-After`, and `/oauth/authorize` opens the console, which asks you to wait. Kaeso keeps at most 1,000 registrations without a sign-in, dropping the oldest first, and the 20 newest sign-in requests of each client. Unknown access tokens count toward [API key throttling](../self-hosting/configuration.md#api-key-throttling).

## Policies

Two policies limit every agent, and no agent can change them:

| Policy | Settings | Default | Changed by |
| --- | --- | --- | --- |
| The instance's | Whether agents may sign in at all, and the most instance admins' agents may have on the instance | On, **Configure** | An instance admin ([instance administration](../console/instance-administration.md#let-agents-in)) |
| An organization's | Whether members' agents may act in it, and the most they may have there | On, **Full access** | A member with **Change member roles** ([organizations and projects](../console/organizations-and-projects.md#let-members-agents-in)) |

Narrowing a policy applies to every agent at its next request. With agents off for the install, every agent gets 403. With agents off for an organization, agents get 403 there and keep working elsewhere.

An organization's and a project's [allowed networks](../console/api-keys.md#allowed-networks) hold agents too: in an organization or project with a list, an agent's call passes only from an address inside it, and otherwise gets 403 `permission_denied` that names the address. The agent's other organizations aren't affected.

## Activity and audit

Kaeso keeps every tool call an agent makes for 90 days: the tool, its target, the result, the time and the IP address. You read it on the agent's page under **Settings** › **Account** › **Agents** ([manage your agents](../console/account.md#manage-your-agents)).

A change an agent makes goes to the audit log like any other, with the actor kind `agent`. `actor.id` is the user it acts for, and `actor.agent` names it with its `id`, `name` and `model`. `by_agents=true` lists only changes by agents, in the instance's, an organization's and a project's audit log.

| Action | Recorded when |
| --- | --- |
| `agent.authorize` | You authorize an agent |
| `agent.update` | You rename an agent |
| `agent.rights_update` | You change an agent's rights |
| `agent.revoke` | You revoke an agent |
| `agent.org_access_revoke` | An organization admin closes the organization to an agent |
| `instance.agents_policy` | An instance admin changes the instance's agent policy |
| `security.agents_policy` | An organization changes its agent policy |

## Platform API routes

The console manages agents through these routes, tagged `agents` in [`openapi.json`](platform-api.md#openapi-document). Routes under `me` need a console session.

| Route | Access | Does |
| --- | --- | --- |
| `GET me/agents`, `GET me/agents/{agent}` | Session | Your agents, newest first, with their model family, client, rights (`grant`, in the organizations and areas open to this session), creation and last use |
| `PATCH me/agents/{agent}` | Session | Changes `name` |
| `PUT me/agents/{agent}/rights` | Session | Replaces the agent's rights within the organizations and areas open to this session; closed ones keep what it had. Giving a sensitive right it didn't have needs a [recent sign-in](platform-api.md#recent-sign-in) |
| `DELETE me/agents/{agent}` | Session | Revokes the agent. Its tokens stop working at once |
| `GET me/agents/{agent}/activity` | Session | Its tool calls, newest first, with IDs outside this session's open organizations and areas left as `null` |
| `GET me/agents/catalogue` | Session | Every right an agent can be given by level, the presets and their ceilings, the instance presets, the rights no agent gets and the model families |
| `GET me/agents/grantable` | Session | What this session could give an agent now, in each open organization and project |
| `POST me/agent-requests/view`, `…/approve`, `…/deny` | Session | The consent page. Each takes the `request` from the page's `#request=` |
| `GET orgs/{org}/agents` | `members.view` | The members' agents that may act in the organization |
| `DELETE orgs/{org}/agents/{agent}` | `members.rights.update`, session | Closes the organization to the agent. Its member can open it again |
| `GET orgs/{org}/security/agents` | `org.view` | The organization's agent policy, `{"allowed": true, "max": "full"}` |
| `PUT orgs/{org}/security/agents` | `members.rights.update`, session | Sets it. `max` is `observer`, `builder`, `operator` or `full` |
| `GET instance/settings/agents` | `instance.system.view` | The instance's agent policy, `{"allowed": true, "max": "configure"}` |
| `PUT instance/settings/agents` | Instance admin, session | Sets it. `max` is `none`, `read`, `configure` or `admin` |

An agent's rights are a `grant`, the same in every route that reads or sets them:

```json
{
  "preset": "builder",
  "customized": false,
  "instance": [],
  "account": ["account.view", "account.keys.view"],
  "orgs": [
    {
      "org": "org_…",
      "included": true,
      "rights": ["org.view", "usage.org.view"],
      "projects": {
        "all": true,
        "rights": ["project.view", "models.view"],
        "selected": []
      }
    }
  ],
  "future_orgs": null
}
```

- `orgs` has one entry per organization of the user. An organization left out, or with `"included": false`, is closed to the agent.
- With `"all": false`, `selected` lists projects as `{"project": "proj_…", "rights": […]}`, and other projects stay closed.
- `future_orgs` is `null`, or `{"rights": […], "project_rights": […]}` for organizations the user joins later. Answers list an organization the agent reaches this way as included, with those rights as far as the user and the organization's policy allow, so saving them back keeps it open.
- `customized` says whether rights changed after choosing the preset. The console then shows the preset it started from.

## Next steps

- [MCP server](mcp.md): Connect a client, sign in, and choose what the agent may do.
- [Platform API](platform-api.md): Call the routes behind every tool with a platform key.
- [MCP portal API](mcp-portal.md): Give clients the tools of a project's own MCP servers.

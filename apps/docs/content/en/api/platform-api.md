---
title: Platform API
description: Authenticate, page through lists, handle errors and find the routes to manage an install over HTTP.
order: 14
---

The Platform API manages everything the console shows: organizations, projects, members, keys, provider keys, models, limits, usage and logs. It lives under `/platform/v1` on your install's domain, and the console uses nothing else.

List an organization's projects with a platform key in `KAESO_PLATFORM_KEY`, and your organization's id in place of `org_…`:

```bash tab="curl"
curl https://kaeso.example.com/platform/v1/orgs/org_…/projects \
  -H "Authorization: Bearer $KAESO_PLATFORM_KEY"
```

```python tab="Python"
import json
import os
import urllib.request

request = urllib.request.Request(
    "https://kaeso.example.com/platform/v1/orgs/org_…/projects",
    headers={"Authorization": f"Bearer {os.environ['KAESO_PLATFORM_KEY']}"},
)
with urllib.request.urlopen(request) as response:
    print(json.load(response))
```

```ts tab="TypeScript"
const url = "https://kaeso.example.com/platform/v1/orgs/org_…/projects";
const response = await fetch(url, {
  headers: { Authorization: `Bearer ${process.env.KAESO_PLATFORM_KEY}` },
});
console.log(await response.json());
```

The answer is a page of projects:

```json
{
  "data": [
    {
      "id": "proj_…",
      "org_id": "org_…",
      "name": "Support bot",
      "content_logging": true,
      "created_at": "2026-10-01T09:30:00Z"
    }
  ],
  "has_more": false,
  "next_cursor": null
}
```

[Automate with the Platform API](automation.md) sets up a project, a model and an app's key step by step.

## OpenAPI document

[`openapi.json`](https://github.com/logicplanes/kaeso/blob/dev/openapi.json) describes every operation: its path, fields, answers and the one right it checks. The gateway generates it from its own code. To get the document of the version you run:

```bash
docker compose exec gateway kaeso-instance openapi > openapi.json
```

## Authentication

| Method | Send | Acts with |
| --- | --- | --- |
| Platform key | `Authorization: Bearer sk-kso-org-…` | The Admin role's rights, in its organization and all its projects |
| API key with platform access | `Authorization: Bearer sk-kso-…` | Its member's or service account's rights, in its own project only |
| Session | The session cookie that the sign-in endpoints under `auth/*` set | Your own rights |
| Agent | `Authorization: Bearer kso_at_…`, the access token from the [MCP server](mcp.md)'s sign-in | Its user's rights, narrowed to what the agent was given and the agent policies ([rights](mcp.md#rights)) |

Use a platform key to automate a whole organization, and a project key for scripts and CI in one project. Sessions serve the console and people with curl. The session cookie is `__Host-kaeso_session`, or `kaeso_session` on an `http://` install at a loopback address such as localhost.

- **Keys reach only `orgs/{org}/*`.** `me/*`, `instance/*` and the signed-in routes of `auth/*` answer keys with 403. Organization-level routes answer project keys with 403.
- **Agents reach routes that name a right.** That is every route under `orgs/{org}/*` a platform key can use, except those whose right [no agent gets](../concepts/rights.md#never-given-to-agents), `instance/*` routes that name an `instance.*` right, and `me/*` routes that name an `account.*` right. Other routes answer agents with 403 ([tools](mcp.md#tools)).
- **Keys go in `Authorization`.** The Platform API never reads `x-api-key`.
- **Platform access is chosen when a key is created**, with `"access": "platform"` or `"both"`. The default is `inference`, and platform access needs the right `keys.platform_access.grant` ([API keys](../console/api-keys.md)).
- **Platform keys are created only in a session**, by someone who holds every right of the Admin role. The same goes for rotating them and changing their allowed networks; `auth/session` says per organization whether the user does, in `can_mint_platform_keys`. They never call models.
- **Keys rotate in one request.** `POST …/keys/{key}/rotate`, `…/service-accounts/{account}/keys/{key}/rotate` and `orgs/{org}/platform-keys/{key}/rotate` take `grace_hours` (0, 1, 24 or 168) and the new key's expiry. They answer with the new key, which keeps the old key's settings, and need what creating that key needs, plus the right to manage it ([rotate a key](../console/api-keys.md#rotate-a-key)).
- **A key for another member is that member's key.** `POST …/members/{user}/keys` answers with the secret once, to a session with a recent sign-in whose user also holds `api.request`. `POST …/members/{user}/key-provisions` answers without one, and the member's own session creates the key with `POST …/key-provisions/{provision}/claim`. Both need `keys.all.create` and make a key that calls models only ([create a key for a member](../console/api-keys.md#create-a-key-for-a-member)).
- **Organization policies apply to sessions and agents.** An organization that requires single sign-on answers the sessions of the accounts it manages with 403, unless they came from its provider; guests' sessions pass. An organization that requires two-factor authentication answers sessions without a second factor with 403. The exception is a session from single sign-on that counts there: its own, or that of the organization that manages the account ([managed accounts](../self-hosting/single-sign-on-accounts.md#managed-accounts)).
- **Unknown keys are throttled.** Too many requests with unknown keys from one address, on both APIs together, get `429 rate_limited` with `Retry-After` ([API key failures](../self-hosting/configuration.md#api-key-failures)).

### Cross-site requests

A request that carries the session cookie and changes something must send `Origin` with your install's origin, such as `Origin: https://kaeso.example.com`. The same holds for every such request to a public `auth/*` endpoint. Browsers send the header themselves, and `Referer` doesn't count in its place. Without it, or with another origin, Kaeso answers `403 permission_denied`, and the message names the address to open Kaeso at.

This keeps other sites from acting with your session, or from signing your browser in to an account of theirs.

- Requests with an API key or a platform key need no `Origin`.
- `GET`, `HEAD` and `OPTIONS` never need it, `GET auth/methods` included.
- A server that calls `POST auth/methods`, `POST auth/password` or `POST auth/oidc/start` sends the install's origin. To send people from another site to single sign-on, link to the console's sign-in page, which asks for their address first ([sign-in and single sign-on](../self-hosting/sign-in.md#the-sign-in-page)).
- `POST auth/saml/{org}/acs` takes a SAML identity provider's answer without `Origin`, since the browser posts it from the provider's page. The provider's signature is what counts there ([SAML single sign-on](../self-hosting/sign-in-saml.md#what-kaeso-checks)).

### Recent sign-in

In a session, some actions need a sign-in within the last 15 minutes. Otherwise Kaeso answers `403 recent_sign_in_required`, and the console asks you to sign in again. You confirm with your password or a sign-in link, or through single sign-on when the account has no other way. Keys and agents never need one: giving an agent a sensitive right needs a recent sign-in instead.

`GET me/sign-in-again` lists how the account can confirm: `password`, `magic_link`, and `set_password` when it has no password yet but can set one through `POST auth/password-reset`. Only when all three are `false` does `sso` list the organizations whose identity provider the account is linked to. The one that manages the account comes first. When that organization requires single sign-on, only its provider confirms.

`POST me/sign-in-again/sso` starts a confirmation at one of them. Kaeso asks the provider for a fresh sign-in (`prompt=login` and `max_age=0`, or `ForceAuthn` over SAML), and only the same account confirms. Kaeso then replaces the session with one from that organization's single sign-on. On failure the browser comes back to `next` with `#sso_error=`, such as `other_account` or `link_required`.

`cannot_confirm` means the provider's answer showed no fresh sign-in: it left out `auth_time`, or carried an earlier sign-in the provider reused (over SAML, an older `AuthnInstant`). `sso` then leaves that organization out, and its connection shows `confirms_sign_in: false` in `GET orgs/{org}/security`.

These actions need a recent sign-in:

- **In organizations and projects.** The rights flagged `recent_sign_in` in `orgs/{org}/rights`. These are `org.delete`, `org.ownership.transfer`, `provider_credentials.create`, `provider_credentials.replace`, `providers.custom.manage`, `mcp_servers.manage`, `webhooks.manage`, `security.sso.manage`, `security.sso.require`, `security.2fa.require`, `guardrails.manage`, `platform_keys.create`, `logs.settings.manage`, `logs.delete` and `keys.platform_access.grant`.
- **In your account.** Changing your email, setting a password when the account has none, and deleting the account. Setting up or turning off two-factor authentication, creating new recovery codes, and linking or unlinking single sign-on need one too.
- **For instance admins.** Changing account creation, organization creation or the allowed domains, choosing automatic updates or changing the release channel, update window or time zone while they are on, applying an update, and scheduling an organization for deletion or deleting it. Making someone an instance admin or removing it, deleting a user, resetting a user's two-factor authentication and appointing an organization's owner need one too. Choosing single sign-on for instance admins needs one too, and only a password or a sign-in link confirms it.

## Conventions

- **Format.** REST with JSON: paths in plural kebab case (`service-accounts`), fields in `snake_case`. Send bodies with `content-type: application/json`; Kaeso answers 400 to a field the endpoint doesn't know.
- **Ids.** A prefix and a time-ordered part: `org_…`, `proj_…`, `usr_…`, `mem_…`, `inv_…`, `svc_…`, `key_…`, `opk_…`, `cred_…`, `model_…`, `alias_…`, `lim_…`, `role_…`, `ses_…`, `req_…`, `evt_…`, `exp_…`, `upd_…`, `agt_…`, `act_…`, `cli_…`, `mcp_…`, `conn_…`, `tool_…`, `tchg_…`, `grant_…`, `call_…`, `video_…`, `imggen_…`, `file_…`, `batch_…`, `whk_…`, `msg_…`, `grd_…`, `shl_…`.
- **Times.** RFC 3339, in UTC. Every response names the install's time zone in `Kaeso-Time-Zone`, such as `Europe/Berlin`, the zone the console shows times in.
- **Money.** Decimal strings, such as `"0.0001"`: `cost` in US dollars, `converted_cost` and spend budgets in the organization's `currency` ([currencies](../concepts/currencies.md#on-the-platform-api)). Send prices and amounts as decimal strings or whole numbers; a JSON fraction such as `0.5` gets 400.
- **Limit amounts.** At most 10^12 requests or tokens, or what is worth 1,000,000,000 USD for a spend budget.
- **Create.** `POST` on the collection, answered with 201 and the new resource.
- **Update.** `PATCH` with only the fields to change. `PUT` sets one whole value, such as a picture, a key policy or the SSO connection.
- **Actions.** `POST …/archive`, `…/disable`, `…/enable`, `…/replace` or `…/restore`. Archiving keeps the record.
- **Delete.** `DELETE` removes something, such as a provider key, a member, a picture or your account. `DELETE orgs/{org}` schedules the organization for deletion instead.
- **Audit.** Every change is written to the audit log of its level, in the same transaction.
- **Request ids.** Every answer carries `kaeso-request-id`.
- **Compression.** A read (`GET`) comes back gzip-compressed when the client sends `accept-encoding: gzip`: JSON, and JSON lines and CSV downloads, but not server-sent events, media or ranges. A browser gets it only for requests from the console's own origin (`sec-fetch-site: same-origin`); a client that sends no cookie, such as one using a platform key, always gets it. Answers to changes aren't compressed. This keeps an attacker who sees only encrypted sizes from guessing secrets in an answer (BREACH).

### Lists

A list takes `limit`, from 1 to 100 with a default of 20, and `after`, the `next_cursor` of the previous page. An organization's projects and members and a project's members, service accounts and keys have short rows, so their `limit` goes up to 1,000. The [MCP server](mcp.md)'s tools keep to 100 there too. Further query parameters filter the list. Lists come in creation order, except request logs and audit logs, which come newest first.

```json
{ "data": [], "has_more": true, "next_cursor": "…" }
```

`next_cursor` is `null` on the last page.

To name what usage, logs and audit events give by id, ask for just those: a project's `keys`, `members` and `service-accounts` and an organization's `members` take `ids`, 1 to 100 ids separated by commas, and answer them on one page. `GET orgs/{org}/service-accounts?ids=…` finds service accounts in any project of the organization. Ids you may not see, or that aren't in the list, are left out without an error; archived keys and service accounts too, unless you add `include_archived=true`. `keys` also takes `search`: part of a name, or of the start and the last four characters a key shows. Never put a whole key into an address.

### Revisions

Catalogue models, limits and custom providers carry a `revision` that goes up with every change. Reading, creating or changing one answers with `ETag: "<revision>"`. Send that tag back in `If-Match` with `PATCH` or `DELETE` to change only the revision you read. If the entry changed since, Kaeso answers `412 conflict`; without `If-Match`, the change applies to the current revision.

### Organizations scheduled for deletion

An organization scheduled for deletion is read-only until it is restored or deleted. Reads work as the caller's rights allow, and its keys don't authenticate at all. Every change in it answers `409 org_scheduled_for_deletion`, leaving it and accepting an invitation to it included. Only `POST orgs/{org}/restore` and the instance admins' `instance/orgs/{org}/*` still work.

`auth/session` marks such an organization in each membership with `org_state` and `org_deletion_due_at`. Its rights there shrink to seeing, exporting and `org.delete`. The session also carries the instance's `org_deletion` policy, with `allowed` and `grace_days`.

## Errors

Every error has the same body:

```json wrap
{
  "error": {
    "type": "permission_denied",
    "message": "You need the right `models.manage` in this project; ask one of its admins for it.",
    "right": "models.manage"
  }
}
```

The message is one short sentence for people, and the console shows it as it is. `param` names the field, query or path parameter at fault. `right` names the right the caller lacks, when that one right would allow the request. `host` names the host to enter instead when an address such as `localhost` leads to Kaeso's own container and Kaeso may reach the computer it runs on. Each is left out when it doesn't apply.

| Status | `type` | When |
| --- | --- | --- |
| 400 | `invalid_request` | The body isn't JSON, or has an unknown field. A parameter has the wrong type or form, or a value is out of range. |
| 401 | `authentication` | No session, key or agent token, or one that is unknown, expired or ended. |
| 403 | `permission_denied` | A missing right, a key or an agent on a route it can't use, a missing `Origin` or an organization policy. Also an install or organization that doesn't allow agents. |
| 403 | `recent_sign_in_required` | The action needs a [recent sign-in](#recent-sign-in). |
| 403 | `other_sign_in_required` | The session came from the single sign-on of an organization that doesn't manage the account, and the action is outside that organization; or it came from single sign-on and the action is instance administration, other than from the organization chosen for instance admins. Sign in with a password or a sign-in link. |
| 404 | `not_found` | The path doesn't exist, or the thing doesn't exist or the caller can't see it. |
| 405 | `invalid_request` | The path doesn't take this method. `Allow` lists the ones it takes. |
| 409 | `conflict` | The change clashes with the current state, such as a name already taken. |
| 409 | `org_scheduled_for_deletion` | A change in an organization scheduled for deletion. |
| 409 | `session_not_carried` | Stopping an agent session none of whose requests goes through Kaeso, such as one a [source](../sources/index.md) only reports ([stop a session](../console/agent-protection.md#stop-a-session)). |
| 412 | `conflict` | `If-Match` names an older revision. |
| 413 | `request_too_large` | The body is larger than `KAESO_BODY_LIMITS_PLATFORM_API`, 1 MiB by default. |
| 429 | `rate_limited` | Too many sign-in attempts or unknown keys from one address, more than five invitations to one email address in an hour, or a limit on a Playground request. `Retry-After` says when to try again. |
| 500 | `internal` | A fault in the gateway. The message names the request id to report. |
| 503 | `unavailable` | Kaeso can't reach a database or another backing service, such as "Kaeso cannot reach its database right now; try again shortly." |
| 429, 502, 503, 504 | `provider_error` | The provider failed, only on [Playground](#playground) requests. |

## Routes

Routes are relative to `/platform/v1`. [`openapi.json`](#openapi-document) lists each one with its fields.

- `auth/*`: First-start setup, sign-in methods, password and two-factor sign-in, sign-in links, password reset, single sign-on with OpenID Connect or SAML, whose service provider metadata is at `auth/saml/{org}/metadata`, sessions, sign-up where the instance allows the address, and invitations. `auth/session` returns the user, their memberships with roles and rights and whether each lets them create platform keys (`can_mint_platform_keys`), the organization that manages the account (`managed_by`), and whether they may create organizations (`can_create_orgs`).
- `me`, `me/*`: Your profile, picture and language (`locale`: `auto`, `en`, `de` or `zh-CN`), email, password, two-factor authentication and recovery codes. Also your sessions, memberships, keys, notifications and agents, how today is going in all your organizations (`today`), the exchange rates (`exchange-rates`), creating an organization and deleting your account.
- `share/{token}`: What a [shared link](../console/share-usage.md) shows, and its preview image (`share/{token}/image.png`). A link for anyone needs no sign-in; a link for members needs a console session of one of the organization's members that meets the organization's sign-in rules; API keys and agents don't open it.
- `notifications/unsubscribe`: The link at the foot of an email: `GET` says which email it stops, `POST` turns that email off. It needs no session and, for mail apps' one-click unsubscribe (RFC 8058), no `Origin`; the signed token in the link is the authority.
- `orgs/{org}/*`: The organization and its picture, members, invitations, roles and rights, and projects. Also the providers Kaeso calls, provider keys, custom providers (`custom-providers`), MCP servers and their tools (`mcp-servers`), whether projects may use the response cache (`response-cache`), security settings with the allowed networks (`security/allowed-networks`), SCIM provisioning (`scim`), organization limits with a preview (`limits`, `limits/preview`) and the models they can count (`limits/models`), guardrails (`guardrails`), shared links (`shared-links`), whether projects may keep responses at providers (`stored-responses`), the projects that call retiring models (`deprecations`), platform keys with their allowed networks, webhooks and their deliveries (`webhooks`), log settings and storage, how things are right now (`overview`), usage with its timeline (`usage/timeline`), its largest groups beside the period before (`usage/split`) and first and last day (`usage/span`), the audit log, ownership transfer, deletion and restoring.
- `orgs/{org}/projects/{project}/*`: The project and its picture, members with their model access, service accounts, keys with their models, limits and allowed networks, the project's allowed networks (`allowed-networks`), and key policy. Also the catalogue, the prices the project pays (`prices`, with `prices/history` and `prices/batch`; the price fields of a model's `overrides` are superseded by them and write through to them), model lines (`lines`) and aliases, retiring models (`deprecations`, `model-lifecycle`), limits with a preview (`limits/preview`), the response cache, the guardrails its requests pass, responses kept at providers (`stored-responses`), the cost in replies (`usage-cost`), the searches Kaeso caps a web search without a cap at under a spend budget (`search-cap`), the MCP servers it uses, their tools (`tools`) and who may call which (`tool-access`), the clients connected to its portal (`portal-grants`), the prompt library (`prompts`) with each prompt's versions, labels and usage, datasets with their items (`datasets`), uploads, exports and copies from the request log, evals (`evals`) with their estimate, results, cancelling and CSV export, content logging, request logs with their most common failures (`logs/errors`), the sessions of coding tools (`logs/sessions`) and the requests running now as server-sent events (`logs/running`), feedback scores on a request (`logs/{log}/feedback`), tool calls (`logs/tool-calls`) and exports, how things are right now (`overview`), usage with `usage/timeline`, `usage/split` and `usage/span`, the audit log and the [Playground](#playground).
- `instance/*`: For instance admins: users and invitations to the install (`users/invites`), organizations, instance settings and the organization whose single sign-on may administer the instance (`instance/settings/admin-sso`), the agent policy, system health, storage and model data with a sync on demand (`kpmr/sync`), updates and the instance audit log.
- `orgs/{org}/agents`, `orgs/{org}/security/agents`, `me/agents/*`, `me/agent-requests/*`: Agents, their rights and the agent policies, tagged `agents` ([routes](mcp-protocol.md#platform-api-routes)).

Most routes under `instance/*` name an `instance.*` right in `openapi.json`. An instance admin's session holds every one, and an instance admin's agent needs each one given ([instance rights](../concepts/rights.md#instance-rights)). Making someone an instance admin, `instance/settings/admin-sso`, setting the agent policy and deleting a user or an organization at once take only a session. In the same way, `me/*` routes that agents can use name an `account.*` right, which a session doesn't need ([account rights](../concepts/rights.md#account-rights)).

Instance admins see every organization's metadata, never its content. They create, rename, schedule for deletion, restore and delete organizations under `instance/orgs`. `POST instance/orgs/{org}/owner` makes any active user an owner, the admin included, which is how an instance admin gets in to manage an organization. The organization's audit log records it.

Instance admins reset a user's two-factor authentication with `POST instance/users/{user}/reset-2fa`, and operators on the server with `kaeso-instance user reset-2fa` ([someone lost their second factor](../self-hosting/troubleshooting.md#someone-lost-their-second-factor)). There are no billing routes: the rights `billing.view` and `billing.manage` are for Kaeso Cloud, flagged `cloud_only` in `orgs/{org}/rights`.

`GET orgs/{org}/providers` needs `org.view` and lists every provider Kaeso calls, the same in every organization. Each provider has:

- its id and name;
- the page where you create its keys (`key_page`);
- how its keys start (`key_prefix`, `null` without a fixed prefix);
- the formats Kaeso calls it with, the default first.

[Supported providers](../concepts/supported-providers.md) shows the same list as a table.

## Roles and rights

Every organization member has one organization role, and every project member and service account has one project role. A role is built in or a custom role of the organization (`role_…`), and you can add rights to it or remove rights from it per member. An organization role also holds rights in every project. [Rights](../concepts/rights.md) lists every right and built-in role.

| Route | Right | Answers with |
| --- | --- | --- |
| `GET orgs/{org}/rights` | `org.view` | Every right by category, with its name, description, flags (`sensitive`, `recent_sign_in`, `cloud_only`, `owner_only`) and the rights it needs. |
| `GET orgs/{org}/roles`, `GET …/roles/{role}` | `org.view` | Built-in and custom roles with their rights and number of holders. `?scope=org` or `?scope=project` filters them. |
| `POST orgs/{org}/roles`, `PATCH …/roles/{role}`, `DELETE …/roles/{role}` | `roles.manage` | Creates, changes or deletes a custom role. An organization has at most 50. |
| `GET orgs/{org}/members/{user}/rights` | `members.view` | A member's effective rights in the organization, in every project and in each project the caller can see, with their sources. |
| `GET orgs/{org}/projects/{project}/members/{user}/rights` | `project.members.view` | A project member's effective rights in this project, with their sources. |
| `GET orgs/{org}/projects/{project}/my-rights` | `project.view` | The caller's own rights in this project, with their sources. |
| `GET orgs/{org}/rights/{right}/grantors` | `members.view` | Up to 10 active members who hold the right and may change rights, owners first. |
| `GET orgs/{org}/projects/{project}/rights/{right}/grantors` | `project.members.view` | The same, for a right in this project. |

Send a grant as `{"role": "developer", "rights_added": [], "rights_removed": []}`. `role` is a built-in role's name or a custom role's id; `preset` is its deprecated name, which 0.13.0 removes. The answer carries `role` as `{id, kind, name}`, the effective `rights` and, for organization grants, `project_rights`. Invitations take `role` and `project_roles: [{project_id, role}]`, and the single sign-on setup takes `default_role`.

Every change of rights follows the [grant rules](../concepts/rights.md#grant-rules):

- Giving a right you don't hold, or changing a member who holds a right you lack, gets 403, such as "You can't grant `audit_log.view`: you don't hold it yourself."
- Giving a right without one it needs, or removing one that another right needs, gets 400, and the message names both. An example is "`logs.delete` needs `logs.storage.view`; remove `logs.delete` too."

An effective right lists its sources:

| Source | The right comes from |
| --- | --- |
| `owner` | Being an owner of the organization |
| `role` | The organization role, for organization rights |
| `project_role` | The project role |
| `added` | A right added to the member |
| `org_role` | The organization role's rights in every project |
| `org_right` | An organization right that reaches into projects, such as `projects.view.all` |
| `key` | An API key acting in the project |

## Playground

The console's [Playground](../console/playground.md) sends requests to the project's models as the signed-in member. Its `playground/` routes need a session and the project right `playground.use`. They answer keys with 403, since apps call models on `/v1`. Calling one of the project's tools through `tools/{tool}/call` needs `playground.use` and `tools.use`, and a person behind the request: a session or a member's key with tool access.

- `GET orgs/{org}/projects/{project}/playground/models`: Lists the models the member can call: the catalogue without embeddings, reranking and realtime models, narrowed by the member's model access. Each has its `mode` (`text`, `image`, `speech`, `sound_effects`, `music`, `transcription`, `video` or `decision`), its name, aliases, reasoning efforts, limits and prices, whether a request can ask it for an effort (`takes_effort`), whether it takes `temperature`, whether the project has a provider key for it, the largest request it takes in `max_request_bytes` (the model API's limits for chats, images, transcripts and decisions, the Platform API's for the other prompts), and for its mode the image options, `voices`, `translations` or `durations`. A model that makes decisions also has `decisions`: the question types and limits its provider takes. A `text` model with `decisions`, such as GPT-6 Luna, takes questions too.
- `POST orgs/{org}/projects/{project}/playground/responses`: Takes an OpenAI Responses request with `"stream": true` and answers with the event stream that `/v1/responses` sends, keepalive comments included.
- `POST orgs/{org}/projects/{project}/playground/images/generations`, `…/images/edits`: Take the bodies of [`/v1/images/generations` and `/v1/images/edits`](images.md) and answer as they do.
- `POST orgs/{org}/projects/{project}/playground/audio/speech`, `…/audio/transcriptions`, `…/audio/translations`: Take the bodies of the [Audio API](audio.md) and answer as it does.
- `POST orgs/{org}/projects/{project}/playground/sound-effects`, `…/music`: Take the bodies of ElevenLabs' [`/v1/sound-generation` and `/v1/music`](elevenlabs.md) and answer with the audio.
- `POST orgs/{org}/projects/{project}/playground/videos`; `GET`, `DELETE …/videos/{video}`; `GET …/videos/{video}/content`: Start a video job as [`/v1/videos`](videos.md) does, follow it, cancel or delete it, and stream its file. A member sees only the videos they started in the Playground.
- `POST orgs/{org}/projects/{project}/playground/decisions`: Takes the body of [`/v1/systemone`](decisions.md), as JSON or multipart, for any model with `decisions`. Kaeso sends it in the format the model's provider takes, and answers in System One's format: `answers` under each question's key, with `usage`.
- `POST orgs/{org}/projects/{project}/tools/{tool}/call`: Calls one of the project's tools with `arguments` through the project's portal, as the caller. The tool must be on and approved, the caller's tool access, a key's own list included, and the tool call rates apply, and the call is logged with the source `playground`. Answers with the tool's `result`, or `error` when the call was refused.

The request takes `model`, `input` (a string or input items), `instructions`, `temperature`, `top_p`, `max_output_tokens`, `reasoning.effort`, `reasoning.summary`, `tools` and `stream`, which must be `true`. `tools` holds Responses `function` tools the model may call; their calls come back in the stream, and Kaeso doesn't run them. `headers` sends up to 20 headers as an app would, for a route's conditions and splits, none that carry credentials. `route` tries a route instead of resolving `model`, which then names its alias, and `alias` names the saved alias that `route` edits. With a [session](automation.md#use-a-session-instead):

```bash
project=https://kaeso.example.com/platform/v1/orgs/org_…/projects/proj_…
curl -N "$project/playground/responses" \
  -b "$JAR" \
  -H "Origin: https://kaeso.example.com" \
  -H "content-type: application/json" \
  -d '{
    "model": "claude-haiku-4-5",
    "input": "Write a haiku about gateways.",
    "stream": true
  }'
```

A Playground request is a model request like any other, made by the member without a key:

- **Same path.** The model resolves in the project's catalogue, aliases and `provider/model` included, and must be within the member's model access. Kaeso uses the project's provider key, and closing the stream cancels the provider's request.
- **Limits.** The member's and the project's rates and budgets apply. Key limits don't, as there is no key.
- **Cost.** A media reply that isn't streamed carries a `kaeso-cost` header, as model API replies do for keys whose owner sees costs ([response headers](replies.md#response-headers)): the amount its log entry will charge, or `unknown` when the model has no price for what it made. A video job's `GET` carries it once the job ended, `0` for one that failed.
- **Usage and logs.** Kaeso charges the request to the project as the member's, and usage by `key` shows it as `playground`. Its log entry has the source `playground` and holds its content when the project logs content. `logs` and `logs/export` filter with `source=api` or `source=playground`.

Errors before the stream starts are Platform API errors:

| Status | `type` | Cause |
| --- | --- | --- |
| 400 | `invalid_request` | `param` is `model` for a model outside the catalogue. It is `stream` for `"stream": false`. A decision the model can't take, such as a box question or too many questions, names `questions`. |
| 413 | `request_too_large` | The body is larger than `max_request_bytes`. |
| 404 | `not_found` | The provider doesn't serve the model to the project's provider key, with the message `/v1` apps get ([models the provider doesn't serve](errors.md#models-the-provider-doesnt-serve)), or the provider answered 404 for something else the request names. |
| 403 | `permission_denied` | The model is outside the member's model access. |
| 409 | `conflict` | The project is archived, or it has no provider key for the model's provider. |
| 409 | `org_scheduled_for_deletion` | The organization is scheduled for deletion. |
| 429 | `rate_limited` | A rate or budget is reached, and the message names it. |
| 503 | `unavailable` | Kaeso can't read the catalogue, the provider keys or the limits, or it is restarting. |
| 429, 502, 503, 504 | `provider_error` | The provider rate-limited the request, failed or refused the provider key, is overloaded, or timed out. |

Once the stream has started, errors arrive as Responses `error` events, as on `/v1`.

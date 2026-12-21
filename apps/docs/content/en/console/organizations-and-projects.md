---
title: Organizations and projects
description: Create organizations and projects, connect single sign-on, and manage their settings.
order: 20
---

An organization holds members, provider keys and projects. A project holds a model catalogue, API keys, service accounts, limits and request logs. People join an organization with an organization role, and each of its projects with a project role.

## Create an organization

In an organization, open the menu at the top of the sidebar (on a phone, at the top left of the screen) and choose **Create organization**. You become its owner, and it starts with no projects. The install decides who may create organizations ([instance settings](instance-administration.md#change-install-settings)).

The same menu lists your organizations and switches between them. Opening Kaeso, or another organization, shows the organization's **Overview**; open a project from there or from the sidebar.

## Read usage

The organization's and each project's **Overview** and **Analytics** show requests, tokens, cost and errors over time. [Read and share usage](share-usage.md) explains every view and how to share it with people who have no account.

## Change organization settings

In an organization, open **Organization settings** in the menu at the top of the sidebar. It has these pages:

| Page | What it holds |
| --- | --- |
| General | Picture, name, currency, time zone for limits and organization id, **Transfer ownership**, and deleting the organization. **Currency** is what the organization shows spend, prices and budgets in ([currencies](../concepts/currencies.md)). **Time zone for limits** is where daily, weekly and monthly limits start over, the instance's by default ([limits and budgets](limits-and-budgets.md#windows)) |
| Members | Members, invitations and roles ([members and roles](members-and-roles.md)) |
| Security | Single sign-on, provisioning, the sign-in requirements, the maximum key lifetime and members' agents |
| Guardrails | Services and built-in rules that check requests and replies ([guardrails](guardrails.md)) |
| Platform keys | Keys for scripts that manage the organization ([platform keys](api-keys.md#platform-keys)) |
| Webhooks | Where the organization's notices go, signed, such as on-call tools and chat ([webhooks](webhooks.md)) |
| Shared links | The organization's read-only links and who may open them ([share usage](share-usage.md)) |
| Logging | Content logging, retention, storage and log deletion ([request logs](log-retention.md#retention)), the [response cache](response-cache.md) and [stored responses](#stored-responses) |
| Audit log | Every change in the organization ([audit log](#read-the-audit-log)) |

A picture is a PNG, JPEG or WebP image, and the console crops it to a square.

## Single sign-on

Members can sign in through your identity provider over OpenID Connect or SAML 2.0, and the organization can require it. [Single sign-on](single-sign-on.md) shows how to connect a provider, verify your email domains, provision members and map groups to roles.

## Let members' agents in

Members can connect agents, such as Claude Code or Codex, that act for them through the [MCP server](../api/mcp.md). Under **Security**, the **Agents** section holds the organization's agent policy. It decides whether those agents may act in the organization, and how far:

| Setting | What it does |
| --- | --- |
| Allow members' agents | On by default. Turned off, every agent gets 403 in this organization at its next request and keeps working elsewhere |
| Most an agent may do | **Observer**, **Builder**, **Operator** or **Full access**, each including the ones before it. **Full access** is the default. An agent never gets more here, whatever its member gave it |

Changing the policy needs **Change member roles** and a console session; no agent can change it. [Agents](../concepts/rights.md#presets) lists what each preset holds.

**Agents with access**, under it, lists the agents that may act in the organization, with their member, model family, and when they were created and last used. Seeing them needs **View members**. **Close access** closes the organization to an agent and needs **Change member roles**. The agent keeps working in its member's other organizations, and its member can open this one to it again.

## Delete an organization

Under **General**, choose **Delete organization** and type the organization's name to confirm. You need the right **Delete organization**, which owners have, and the install must allow deleting organizations.

1. Every API key of the organization stops working at once, and Kaeso emails the members.
2. For a grace period, 7 days unless the install sets another, the organization is read-only and every page shows a banner. An owner can still choose **Restore organization**.
3. After the grace period, Kaeso deletes its projects, keys, provider keys, settings, usage and logs for good. Once the grace period has ended, the organization can't be restored any more, even before Kaeso has finished deleting it.

## Read the audit log

The organization's **Audit log**, in **Organization settings**, records every change in the organization. A project's **Audit log**, in the project's sidebar, records every change in that project.

Each entry shows when it happened, who made the change, the action and its target. Filter by actor, action, target id and days. Choose an entry to see the IP address, user agent and request id, any change of rights, and the values before and after. A target that still exists shows its name, and opens with a click when you may see it: in a project, a member, key, model, alias, service account, limit, tool grant or the project's settings. A deleted target keeps the name it had, without a link.

An agent's change shows the picture of the member it acts for, with a small bot badge at its lower right. Hover over it to see the member, the agent and its model family. The **Agents** filter shows only the changes agents made, and the Platform API names the agent in `actor.agent` ([activity and audit](../api/mcp-protocol.md#activity-and-audit)).

A member's sheet opens the audit log at their changes with **Their changes**, and at the changes made to them with **Changes to them**, for people who may read that log: under **Members** in **Organization settings** the organization's, in a project its own.

| To | Right |
| --- | --- |
| Read the organization's audit log | **View audit log** |
| Export it as JSON Lines, with the current filters | **Export audit log** |
| Read a project's audit log | **View project audit log** |

## Create a project

On **Projects**, choose **Create project** and give it a name. You become the project's admin. Creating a project needs the right **Create projects**.

**Archived** lists archived projects, and **All** every project. Search finds a project by name, and each project shows its requests in the last 30 days to people who can see the organization's usage. For them, **Sort** puts the projects with the most requests first, or, with **View org costs**, the ones with the highest cost; projects without requests or cost come last, by name. The address keeps the order, so you can share it.

All of an organization's projects are alike. People who join the organization join no project by it: an invitation names the projects they join, and anyone else is added on a project's **Members** page.

## Change project settings

A project's **Settings** page holds these settings:

| Setting | What it does |
| --- | --- |
| Picture, project name | Shown in the sidebar and in request logs |
| Project id | The id the Platform API uses |
| Maximum key lifetime | **Use the organization's limit**, or a shorter maximum for new keys in this project |
| Content logging | Whether request and reply bodies are kept with their log entries. It can't be on while the organization has it off |
| Keep media | Whether logged content keeps its images, audio and files ([request logs](log-retention.md#media-in-requests-and-replies)). It can't be on while the organization keeps none |
| Retries | How many times, from **Never** to 3, a request that names a model, or an alias step without its own, tries the model again after a dropped connection, a 5xx or an overloaded provider ([alias routes](../concepts/alias-routes.md#fallbacks)) |
| Response cache | Whether repeated identical requests get a stored reply, and for how long ([response cache](response-cache.md#turn-the-cache-on)) |
| Guardrails | The organization's guardrails this project's requests pass, in order ([guardrails](guardrails.md#choose-the-projects)) |
| Allow responses stored at the provider | Whether Responses apps may let the provider keep their responses and continue them ([stored responses](#stored-responses)). It can't be on while the organization doesn't allow it |
| Cost in replies | Whether a reply's usage object says what the request cost ([cost in replies](../api/replies.md#cost-in-replies)). On by default; off for apps that refuse members their provider's API doesn't define |
| Web searches under a spend budget | How many searches, 5 by default, Kaeso caps a web search the app sent without a cap at while a spend budget applies, or **Refuse the request** ([a web search without a cap](../concepts/limits.md#a-web-search-without-a-cap)). Shown to those who see limits; changing it needs **Manage limits** |
| Model retirement | Whether aliases move to a retired model's replacement on its shutdown day, and whether requests to it get the replacement ([model lifecycle](../concepts/model-lifecycle.md)) |
| Archive project | Archives the project with its keys and service accounts, for good. Its keys stop working at once |

![A project's Settings page with its picture, name and id, the key lifetime and the allowed networks](images/project-settings.webp "A project's Settings: the settings follow in the order of the table.")

Kaeso archives projects and never deletes them, so their usage and logs stay. Any project can be archived.

## Stored responses

An app that speaks OpenAI's Responses format can ask OpenAI to keep a response and continue the conversation later with `previous_response_id`, instead of sending the whole conversation each time ([conversation state](https://developers.openai.com/api/docs/guides/migrate-to-responses)). OpenAI then keeps the conversation for 30 days. That is a decision about where your data lives, so it is off until both switches are on:

1. An organization admin opens **Organization settings**, then **Logging**, and turns on **Allow responses stored at the provider**. This needs the **Edit organization** right. Turning it off stops it in every project.
2. A project admin turns on **Allow responses stored at the provider** in the project's **Settings**.

Then, for requests in the Responses format to an OpenAI model with an OpenAI API key:

- Kaeso records each response OpenAI keeps for the project: unless the request sends `store: false`, since OpenAI keeps responses by default. It keeps only a hash of the response's id, with the project, the provider key and the model.
- `previous_response_id` continues a response only in the project that stored it, with the provider key that stored it. Another project gets `404` as if the response didn't exist, even when both projects share the provider key.
- `GET /v1/responses/{response_id}` reads a stored response and `DELETE /v1/responses/{response_id}` deletes it at OpenAI, with the same checks.
- Limits reserve the earlier conversation's tokens too, since OpenAI bills them as input, and the response cache lets these requests pass.

Kaeso refuses `store: true` and `previous_response_id` with `400`, naming the field, when either switch is off, when the model is called in another format or at a provider that keeps no responses, or when the project's key is an account sign-in such as a ChatGPT plan; when a switch is off, Kaeso sends `store: false` so OpenAI keeps nothing by default. An alias moves on from a step that can't continue the response to its next step. `conversation`, `background: true` and `item_reference` items stay refused everywhere, apart from references to reasoning and text before a tool call, which Kaeso puts back from what it kept ([format translation](../concepts/format-translation.md#responses-apps-that-keep-store-on)); `/v1/responses` batch files follow the same rules and refuse those too. Turning the switches off leaves the responses OpenAI already keeps there until they expire; delete them first if you need to.

## Next steps

- [Single sign-on](single-sign-on.md): Let members sign in through your identity provider, and require it.
- [Members and roles](members-and-roles.md): Invite people and give them roles in the organization and its projects.
- [Provider keys](provider-keys.md): Connect the model provider keys your projects call models with.
- [Keep, export and delete logs](log-retention.md): Choose what the organization keeps, and for how long.

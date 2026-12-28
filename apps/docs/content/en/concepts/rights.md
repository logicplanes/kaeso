---
title: Rights
description: Look up every right in organizations, projects, the instance and accounts, who holds it, and the rules for giving it.
order: 4
---

A right allows one kind of action and is written `resource.action`, such as `keys.all.view`. Every Platform API operation under `orgs/{org}` checks exactly one right, on the organization or the project in its path. [Members and roles](../console/members-and-roles.md) shows how to give roles and rights in the console.

Managing your own account needs no right in a console session. Instance administration is a flag on a user, not a role: it gives every [instance right](#instance-rights) and no rights in organizations or projects. Agents need each instance and [account right](#account-rights) given to them ([agents](#agents)).

## Notes

The tables below mark some rights with these notes:

- **Needs.** The right can be given only together with the rights it names. Every organization right also needs `org.view`, and every project right `project.view`. Kaeso refuses a change that gives a right without what it needs, but never changes rights already stored.
- **Sensitive.** The right exposes sensitive data or is hard to undo. Give it with care.
- **Recent sign-in.** Using the right from a console session needs a sign-in in the last 15 minutes.
- **Kaeso Cloud only.** The right has no effect on a self-hosted install.

## Roles

Every organization member has one organization role. Every project member and service account has one project role. You can also add or remove single rights on top of a role. A change to a role applies to everyone who holds it.

Built-in roles are the same in every organization, and nobody can change them. Their ids in the Platform API are their names in lowercase.

| Organization role | Description |
| --- | --- |
| Owner | Holds every right, now and in future releases; only owners manage owners. |
| Admin | Manages the organization and every project, except deleting it, transferring ownership and changing billing. |
| Billing | Manages billing and sees usage and costs across all projects. |
| Developer | Creates projects and sees usage, costs, provider keys and MCP servers; works in the projects they are added to. |
| Auditor | Reads the whole organization for reviews, including the audit log and every project, and changes nothing; never sees prompts or outputs. |
| Member | Sees the organization and its members; works in the projects they are added to. |

| Project role | Description |
| --- | --- |
| Admin | Manages the project: members, keys, service accounts, models, tools, limits, logs and settings. |
| Developer | Calls models and tools, chooses the project's tools, and reads the project, including prompts and outputs. |
| Viewer | Reads the project's settings, models, tools, limits, keys, usage and log metadata, and uses its tools. |

### What each built-in role holds

An organization role also holds rights in every project, on top of the member's own project role there:

| Organization role | Organization rights | Rights in every project |
| --- | --- | --- |
| Owner | All, including those of future releases | All |
| Admin | All except `org.delete`, `org.ownership.transfer` and `billing.manage` | All |
| Billing | `org.view`, `members.view`, `projects.view.all`, `logs.storage.view`, `usage.org.view`, `costs.org.view`, `usage.share`, `billing.view`, `billing.manage`, `org.limits.view`, `org.limits.manage` | None |
| Developer | `org.view`, `members.view`, `projects.create`, `provider_credentials.view`, `providers.custom.view`, `mcp_servers.view`, `guardrails.view`, `logs.storage.view`, `usage.org.view`, `costs.org.view`, `usage.share`, `org.limits.view` | None |
| Auditor | `org.view`, `members.view`, `projects.view.all`, `provider_credentials.view`, `providers.custom.view`, `mcp_servers.view`, `guardrails.view`, `platform_keys.view`, `webhooks.view`, `logs.storage.view`, `usage.org.view`, `costs.org.view`, `billing.view`, `audit_log.view`, `audit_log.export`, `org.limits.view` | The Viewer's without `tools.use`, and `project.audit_log.view` |
| Member | `org.view`, `members.view`, `usage.share` | None |

| Project role | Rights |
| --- | --- |
| Admin | All project rights |
| Developer | The Viewer's, and `api.request`, `playground.use`, `keys.own.create`, `keys.own.manage`, `logs.content.view`, `logs.feedback.manage`, `tools.manage`, `sources.manage`, `prompts.manage`, `datasets.view`, `datasets.manage`, `datasets.logs.add`, `evals.view`, `evals.run` |
| Viewer | `project.view`, `project.members.view`, `service_accounts.view`, `keys.all.view`, `models.view`, `tools.view`, `tools.use`, `limits.view`, `logs.metadata.view`, `sources.view`, `prompts.view`, `usage.view`, `costs.view` |

Two organization rights also reach into every project. `projects.view.all` gives `project.view`, and `projects.archive.any` gives `project.view` and `project.archive`.

A member's rights in a project add up from three sources: their project role, their organization role's rights in every project, and what these two rights reach. Joining an organization adds a member to no project: they join the projects their invitation names, or the ones they are added to later.

### Custom roles

- With `roles.manage`, an organization can define up to 50 custom roles, for the organization or for projects. Organization roles hold organization rights and rights in every project. Project roles hold project rights.
- Anyone with `org.view` sees the custom roles.
- A name has 1 to 50 characters and is unique per organization and scope, ignoring case. It can't be `custom` or the name of a built-in role of that scope. A description has at most 200 characters. Both are one line, without invisible characters.
- Custom roles can't make owners. Owner is only the built-in role, and only owners hold `org.ownership.transfer`: no custom role or individual change can give it.
- You can't delete a role that a member, an active service account or a pending invitation holds. Nor can you delete the role that people who arrive through single sign-on get.

## Grant rules

Every change of roles and rights follows these rules:

1. **Give only what you hold.** You can give only rights you hold yourself, in the same scope: organization rights in the organization, project rights in that project. You can give rights in every project only if you hold them in every project. The rule applies when you:
   - change a member's role or rights;
   - invite someone or resend an invitation;
   - add a project member;
   - create or change a service account or a custom role;
   - choose the single sign-on role.
2. **Act only on peers.** You can change a member's role and rights, or remove the member, only if you hold every right the member holds in that scope. In a project, that includes the rights their organization role gives them there. The same goes for changing or archiving a service account.
3. **Owners manage owners.** Only owners make, change, remove and invite owners, in the organization and in each of its projects, and only an owner transfers ownership. An organization never loses its last owner.
4. **Needs are checked.** Kaeso checks what every right a change gives needs. A change can't remove a right that a remaining right needs, even when that remaining right already lacks another of its needs. Kaeso refuses a change to a custom role that would leave a holder with a right but without one it needs. The holders' own rights never change with it.
5. **Keys have no rights of their own.** An API key acts as its member or service account in its project. An organization's platform key acts with the Admin role's rights in its organization.

[Platform API](../api/platform-api.md) describes the routes for rights, roles and grants.

## Organization rights

### Organization

| Right | Name | What it allows | Notes |
| --- | --- | --- | --- |
| `org.view` | View organization | See the organization, its settings and its roles. |  |
| `org.update` | Edit organization | Rename the organization and change its picture and general settings. |  |
| `org.delete` | Delete organization | Schedule the organization for deletion, or restore it while it waits. | sensitive; recent sign-in |
| `org.ownership.transfer` | Transfer ownership | Make another member an owner in your place; only owners hold it. | sensitive; recent sign-in; needs `members.view` |
| `webhooks.view` | View webhooks | See the organization's webhooks, what they receive and their last deliveries (never secrets). |  |
| `webhooks.manage` | Manage webhooks | Add, change, test and delete webhooks, and rotate their signing secrets. | sensitive; recent sign-in; needs `webhooks.view` |

### Members & access

| Right | Name | What it allows | Notes |
| --- | --- | --- | --- |
| `members.view` | View members | See members, their roles and their rights. |  |
| `members.invite` | Invite members | Invite people by email with a role you could grant yourself. | needs `members.view` |
| `members.invites.revoke` | Cancel invites | Cancel pending invitations. | needs `members.view` |
| `members.remove` | Remove members | Remove members from the organization and archive their keys in it. | sensitive; needs `members.view` |
| `members.rights.update` | Change member roles | Change members' org roles and individual org rights. | needs `members.view` |
| `roles.manage` | Manage roles | Create, edit and delete the organization's custom roles. |  |

### Projects

| Right | Name | What it allows | Notes |
| --- | --- | --- | --- |
| `projects.view.all` | View all projects | See every project, including ones the member isn't in. |  |
| `projects.create` | Create projects | Create projects; the creator becomes their admin. |  |
| `projects.archive.any` | Archive any project | Archive any project and all its keys. | sensitive; needs `projects.view.all` |

### Providers

| Right | Name | What it allows | Notes |
| --- | --- | --- | --- |
| `provider_credentials.view` | View provider keys | See the organization's provider keys (metadata only, never secrets). |  |
| `provider_credentials.create` | Add provider keys | Add provider keys to the organization. | recent sign-in; needs `provider_credentials.view` |
| `provider_credentials.replace` | Change provider keys | Replace and rename provider keys, choose each provider's default and assign keys to projects. | recent sign-in; needs `provider_credentials.view` |
| `provider_credentials.delete` | Delete provider keys | Remove a provider key from the organization. | sensitive; needs `provider_credentials.view` |
| `providers.custom.view` | View custom providers | See the organization's custom providers, with their addresses and formats. |  |
| `providers.custom.manage` | Manage custom providers | Add, change and delete the organization's custom providers, the endpoints that get its requests and keys. | sensitive; recent sign-in; needs `providers.custom.view` |

### MCP servers

| Right | Name | What it allows | Notes |
| --- | --- | --- | --- |
| `mcp_servers.view` | View MCP servers | See the organization's MCP servers, their tools and how Kaeso signs in to them (never secrets). |  |
| `mcp_servers.manage` | Manage MCP servers | Add, sign in to, change and delete MCP servers, and approve their changed tools. | sensitive; recent sign-in; needs `mcp_servers.view` |

### Security

| Right | Name | What it allows | Notes |
| --- | --- | --- | --- |
| `security.sso.manage` | Manage SSO | Configure the organization's identity provider and the role of people who arrive through it. | recent sign-in |
| `security.sso.require` | Require SSO | Require the accounts this organization manages to sign in only through its SSO. | sensitive; recent sign-in |
| `security.2fa.require` | Require two-factor | Require two-factor authentication for members. | recent sign-in |
| `security.key_policy.manage` | Set key lifetime | Set the organization's maximum key lifetime. |  |
| `security.allowed_networks.manage` | Set allowed networks | Set the networks the organization's API keys may be used from. | recent sign-in |
| `guardrails.view` | View guardrails | See the organization's guardrails and the projects that use them (never their secrets). |  |
| `guardrails.manage` | Manage guardrails | Add, change, test and delete guardrails, and choose the projects that use them. | sensitive; recent sign-in; needs `guardrails.view` |

### Keys

| Right | Name | What it allows | Notes |
| --- | --- | --- | --- |
| `platform_keys.view` | View platform keys | See the organization's platform keys (metadata). |  |
| `platform_keys.create` | Create platform keys | Create and rotate organization platform keys, which manage everything at org level. | sensitive; recent sign-in; needs `platform_keys.view` |
| `platform_keys.revoke` | Disable platform keys | Disable, enable or archive organization platform keys. | needs `platform_keys.view` |

### Logs & data

| Right | Name | What it allows | Notes |
| --- | --- | --- | --- |
| `logs.settings.manage` | Manage log settings | Set log retention and switch content logging and kept media on or off for the organization. | sensitive; recent sign-in |
| `logs.storage.view` | View log storage | See how many log entries exist and how much space they take. |  |
| `logs.delete` | Delete logs | Delete the organization's logs for a time range. | sensitive; recent sign-in; needs `logs.storage.view` |

### Usage & billing

| Right | Name | What it allows | Notes |
| --- | --- | --- | --- |
| `usage.org.view` | View org usage | See usage across all projects. |  |
| `costs.org.view` | View org costs | See costs across all projects. | needs `usage.org.view` |
| `usage.share` | Share usage | Share read-only links to the usage, member stats and budgets one can see, and change and revoke one's own. |  |
| `usage.share.manage` | Manage shared links | See, change and revoke everyone's shared links, and choose who links may reach and for how long. | sensitive; needs `usage.share` |
| `billing.view` | View billing | See plan, invoices and payment status (Kaeso Cloud). | Kaeso Cloud only |
| `billing.manage` | Manage billing | Change the plan and payment method (Kaeso Cloud). | Kaeso Cloud only; needs `billing.view` |

### Audit

| Right | Name | What it allows | Notes |
| --- | --- | --- | --- |
| `audit_log.view` | View audit log | Read the organization's audit log. |  |
| `audit_log.export` | Export audit log | Export the organization's audit log. | needs `audit_log.view` |

### Limits & budgets

| Right | Name | What it allows | Notes |
| --- | --- | --- | --- |
| `org.limits.view` | View organization limits | See the organization's limits and budgets, which count across its projects. |  |
| `org.limits.manage` | Manage organization limits | Add, change and remove the organization's limits and budgets. | needs `org.limits.view` |

## Project rights

### Project

| Right | Name | What it allows | Notes |
| --- | --- | --- | --- |
| `project.view` | View project | See the project and its settings. |  |
| `project.update` | Edit project | Rename the project and change its settings and picture. |  |
| `project.archive` | Archive project | Archive this project and all its keys. | sensitive |

### Members & access

| Right | Name | What it allows | Notes |
| --- | --- | --- | --- |
| `project.members.view` | View members | See the project's members, their roles and their rights. |  |
| `project.members.add` | Add members | Add organization members to the project with a role you could grant yourself. | needs `project.members.view` |
| `project.members.remove` | Remove members | Remove members from the project and archive their keys in it. | needs `project.members.view` |
| `project.members.rights.update` | Change member roles | Change members' project roles and individual project rights. | needs `project.members.view` |
| `service_accounts.view` | View service accounts | See the project's service accounts and their rights. |  |
| `service_accounts.create` | Create service accounts | Create service accounts with rights you hold yourself. | needs `service_accounts.view` |
| `service_accounts.rights.update` | Change service accounts | Rename service accounts and change their roles and rights. | needs `service_accounts.view` |
| `service_accounts.archive` | Archive service accounts | Archive service accounts and their keys. | needs `service_accounts.view` |

### Model use

| Right | Name | What it allows | Notes |
| --- | --- | --- | --- |
| `api.request` | Call models | Call the project's models through the Model API. |  |
| `playground.use` | Use the Playground | Call the project's models from the console Playground. |  |

### Keys

| Right | Name | What it allows | Notes |
| --- | --- | --- | --- |
| `keys.own.create` | Create own keys | Create and rotate API keys for oneself. |  |
| `keys.own.manage` | Manage own keys | Disable, enable or archive one's own API keys. |  |
| `keys.all.view` | View all keys | See every key in the project (metadata). |  |
| `keys.all.manage` | Manage all keys | Disable, enable or archive anyone's keys in the project. | needs `keys.all.view` |
| `keys.all.create` | Create keys for members | Provision user-owned API keys for other eligible members of this project. | sensitive; needs `project.members.view`, `keys.all.view` |
| `service_accounts.keys.create` | Create service account keys | Create and rotate keys for the project's service accounts. | needs `service_accounts.view` |
| `keys.platform_access.grant` | Give keys platform access | Give a new key access to the Platform API. | sensitive; recent sign-in |
| `security.key_policy.project.manage` | Set key lifetime | Set the project's maximum key lifetime. |  |
| `security.allowed_networks.project.manage` | Set allowed networks | Set the networks the project's API keys may be used from. | recent sign-in |

### Models

| Right | Name | What it allows | Notes |
| --- | --- | --- | --- |
| `models.view` | View models | See the project's models, aliases and routing. |  |
| `models.manage` | Manage models | Add, change and remove models and aliases. | needs `models.view` |
| `prices.manage` | Manage prices | Set, schedule and remove the prices the project pays for its models. | needs `models.view` |

### Tools

| Right | Name | What it allows | Notes |
| --- | --- | --- | --- |
| `tools.view` | View tools | See the project's MCP servers and tools, and the clients connected to its portal. |  |
| `tools.manage` | Manage tools | Choose the project's servers and tools, who may use them, and disconnect clients. | needs `tools.view` |
| `tools.use` | Use tools | Call the project's tools through its MCP portal. | needs `tools.view` |

### Limits & budgets

| Right | Name | What it allows | Notes |
| --- | --- | --- | --- |
| `limits.view` | View limits | See project, member and key limits, budgets and model access. |  |
| `limits.manage` | Manage limits | Change project, member and key limits, budgets and model access. | needs `limits.view` |
| `sessions.stop` | Stop sessions | Stop the project's agent sessions, ending their running requests, and let them go on. | needs `logs.metadata.view` |

### Logs & data

| Right | Name | What it allows | Notes |
| --- | --- | --- | --- |
| `logs.metadata.view` | View request logs | See request logs: model, tokens, cost, latency, status and key. |  |
| `logs.content.view` | View prompts and outputs | See request and response bodies in the logs. | sensitive; needs `logs.metadata.view` |
| `logs.export` | Export logs | Export the project's request logs. | sensitive; needs `logs.metadata.view` |
| `logs.feedback.manage` | Score requests | Give a logged request feedback scores and remove them. | needs `logs.metadata.view` |
| `logs.content.manage` | Switch content logging | Switch content logging and kept media on or off for this project. | sensitive |
| `sources.view` | View sources | See the project's sources, how each is set up and what it reported last (never keys). |  |
| `sources.manage` | Manage sources | Add, change, disable and archive the project's sources and replace their keys. | needs `sources.view` |

### Prompts & evals

| Right | Name | What it allows | Notes |
| --- | --- | --- | --- |
| `prompts.view` | View prompts | See the project's prompts, their versions and labels, and how each version is used. |  |
| `prompts.manage` | Manage prompts | Add prompts and versions, move labels and archive prompts. | needs `prompts.view` |
| `datasets.view` | View datasets | See the project's datasets and their items, which hold prompts and replies, and export them. | sensitive |
| `datasets.manage` | Manage datasets | Add, change, upload and archive datasets and their items. | sensitive; needs `datasets.view` |
| `datasets.logs.add` | Add logged requests to datasets | Copy logged requests and their replies into the project's datasets. | sensitive; needs `datasets.view`, `logs.content.view` |
| `evals.view` | View evals | See the project's evals with their replies, scores and costs, and export them. | sensitive; needs `datasets.view` |
| `evals.run` | Run evals | Start and cancel evals, which call models as you and count against your limits. | sensitive; needs `evals.view`, `datasets.view` |

### Usage & costs

| Right | Name | What it allows | Notes |
| --- | --- | --- | --- |
| `usage.view` | View usage | See the project's usage. |  |
| `costs.view` | View costs | See the project's costs. | needs `usage.view` |

### Audit

| Right | Name | What it allows | Notes |
| --- | --- | --- | --- |
| `project.audit_log.view` | View project audit log | Read the audit log of changes in this project. |  |

## Instance rights

Every route under `instance/*` checks one of these rights. An instance admin's console session holds all of them. An agent needs each one given, by an instance admin, within the instance's agent policy. Every instance right also needs `instance.system.view`.

| Right | Name | What it allows | Notes |
| --- | --- | --- | --- |
| `instance.system.view` | View the system | See the system and its model data, the instance settings and the update status. |  |
| `instance.settings.manage` | Change instance settings | Change general, mail, logging, time zone and account settings, send a test email, and fetch model data now. | sensitive |
| `instance.updates.manage` | Manage updates | Look for new releases now, and change the update settings while updates are manual. | sensitive |
| `instance.updates.apply` | Apply updates | Install a release now, turn automatic updates on, and choose when they install. | sensitive; needs `instance.updates.manage` |
| `instance.users.view` | View users | See every account of the instance and its organizations. |  |
| `instance.users.manage` | Manage users | Invite, deactivate and reactivate accounts, end their sessions and reset their two-factor. | sensitive; needs `instance.users.view` |
| `instance.orgs.view` | View organizations | See every organization with its members, projects and usage. |  |
| `instance.orgs.manage` | Manage organizations | Create and rename organizations, appoint owners and schedule or cancel their deletion. | sensitive; needs `instance.orgs.view` |
| `instance.audit_log.view` | View instance audit log | Read the instance audit log. |  |
| `instance.audit_log.export` | Export instance audit log | Export the instance audit log. | needs `instance.audit_log.view` |

Turning automatic updates on needs `instance.updates.apply` and a recent sign-in. While they are on, changing the release channel or the update window moves what installs and when, so it needs the same; changing the time zone needs them besides `instance.settings.manage`. Switching to manual updates, and changing the settings while updates are manual, needs only `instance.updates.manage`.

## Account rights

The routes under `me/*` that an agent can use check one of these rights. A console session needs none of them. Every account right also needs `account.view`, which every agent holds.

| Right | Name | What it allows | Notes |
| --- | --- | --- | --- |
| `account.view` | View the account | See the profile, organizations, notification settings and what's new. |  |
| `account.update` | Edit the profile | Change the name, picture, language and appearance. |  |
| `account.keys.view` | View personal keys | See the account's API keys in every project (metadata). |  |
| `account.keys.manage` | Manage personal keys | Disable, enable or archive the account's API keys. | sensitive; needs `account.keys.view` |
| `account.notifications.manage` | Change notifications | Choose which emails the account gets. |  |
| `account.memberships.leave` | Leave organizations | Leave organizations the account belongs to. | sensitive |

## Agents

An agent connects through the [MCP server](../api/mcp.md) and acts for the user who authorized it. It never holds a right its user lacks, and the user chooses which of their rights it gets.

### Presets

The console offers four presets for an agent. Each is a starting point, and you can add or remove single rights on top of it.

| Preset | Organization rights | Project rights | Account rights | Instance preset |
| --- | --- | --- | --- | --- |
| Observer | `org.view`, `members.view`, `projects.view.all`, `mcp_servers.view`, `guardrails.view`, `webhooks.view`, `logs.storage.view`, `usage.org.view`, `costs.org.view`, `audit_log.view`, `org.limits.view` | `project.view`, `models.view`, `tools.view`, `limits.view`, `logs.metadata.view`, `prompts.view`, `usage.view`, `costs.view`, `project.audit_log.view` | `account.view` | Read |
| Builder | The Developer role's | The Developer role's without `logs.content.view`, `tools.use` and the `datasets.*` and `evals.*` rights, and `models.manage` | `account.view`, `account.keys.view` | None |
| Operator | The Admin role's, without the rights never given to agents | All but `tools.use` | All but `account.keys.manage` and `account.memberships.leave` | Configure |
| Full access | All but the rights never given to agents | All but `tools.use` | All | Admin |

Builder is the default. The instance preset applies only to instance admins:

| Instance preset | Rights |
| --- | --- |
| None | None |
| Read | `instance.system.view`, `instance.users.view`, `instance.orgs.view`, `instance.audit_log.view` |
| Configure | Read's, and `instance.settings.manage`, `instance.updates.manage` |
| Admin | All instance rights |

### Effective rights

Kaeso works out an agent's rights again on every request, so a change to the user, a role or a policy applies at once:

- **In an organization:** the rights the agent was given there, that its user holds now, within the organization's agent policy. The policy names a preset, and agents get at most the rights of that preset and the presets before it.
- **In a project:** the project rights the agent was given there, within the same policy, and those that `projects.view.all` or `projects.archive.any` reach. Only those two rights held by the agent itself reach into projects. The user must hold every one of them in the project.
- **On the instance:** the instance rights the agent was given, while its user is an instance admin, within the instance's agent policy.
- **In the account:** the account rights the agent was given, and always `account.view`.

An organization that doesn't allow agents is closed to every agent. An instance that doesn't allow agents stops them all.

### Never given to agents

No agent gets `org.ownership.transfer`, `security.sso.manage`, `security.sso.require`, `webhooks.manage` or `tools.use`: an MCP client reaches a project's tools only through the project's portal, signed in by a person, and only a person chooses where the organization's notices go. Agents also can't widen their own access, authorize other agents or manage anyone's agents. They never touch account security: the email address, password, two-factor authentication, recovery codes, sessions, links to single sign-on and deleting the account. [Tools](../api/mcp.md#tools) lists actions that no agent has a tool for.

### Sensitive rights

A right that is sensitive or needs a recent sign-in in the tables above is sensitive for agents, and the console marks it with ⚠. Giving it to an agent needs a sign-in within the last 15 minutes and a confirmation. The agent then uses it without a recent sign-in of its own.

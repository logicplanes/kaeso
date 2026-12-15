---
title: Guides
description: Connect providers, add models, hand out keys, set limits and follow every request, mostly from the console.
order: 2
---

Each guide covers one job, from connecting a provider to reading a request's log. Most of them happen in the console, the web interface at your install's domain, such as `https://kaeso.example.com`. Sign in with your email address; [sign-in and single sign-on](../self-hosting/sign-in.md) explains what the sign-in page offers.

The guides follow the order a new team needs them: providers, models and keys first, then limits and logs, then the tools for quality and teams.

## Find your way around the console

The sidebar has two parts. The narrow rail on the left is always there: your organization's picture at its top switches organization and opens **Organization settings**; under it **Home** shows the navigation, **Search** opens the command palette and **Settings** shows every settings page. At its foot are the **Documentation**, the month's budget and your picture. Pressing the area you are in, or [, hides the panel beside the rail and shows it again.

The panel is titled with the organization's name. **···** beside it opens **Organization settings**, and **+** creates what you may create from there: what the page you are on offers first, then a key or a service account in the project, a project, an invitation or an organization. The panel starts with the organization's **Overview** and **Analytics**, then **Recent**, the keys, models, members, service accounts and requests you opened last in it, and **Organization** with its providers and MCP servers, and under **More** its members, limits, audit log and other settings. Under **Projects** every project holds its pages: its overview, request logs, playground, API keys and models, and its other pages under **More**. The project you are in is open; **All projects** at the end opens the projects page. Sections, projects and **More** fold from their row, and the sidebar remembers what you folded; the arrow keys move through the rows, open them and fold them.

The ring at the rail's foot shows how much of the month's spend budget the organization or project has used, when it has one that counts all its spend from the 1st and you may see its limits and costs; pointing at it says the share. Your picture's menu opens **Account settings**, **Instance** for instance admins, **Send feedback** and the theme. What the sidebar lists depends on your [rights](members-and-roles.md).

Press ⌘K, or Ctrl+K, to search pages, keys, models and members, to create things, or to switch organization or project. Paste a request's id, `req_…` from its `kaeso-request-id` header, to open it in the current project's request log.

When no field has focus, single keys work too, such as `c` to create on the current page or `g` `k` to go to API keys. Every page of a project has its own `g` key, such as `g` `y` for the playground. Press `?` to list every shortcut that works where you are, with the keys of the request logs, tool calls and route editor.

![The command palette open over a project's overview, listing the project's pages with their shortcuts](images/command-palette.webp "The command palette lists pages first; type to search keys, models and members.")

A list, such as API keys or members, is a single Tab stop. Move between its rows with the arrow keys or `j` and `k`, and open one with Enter.

## See the version and what's new

**About**, the last page of the settings, is open to everyone. It shows the version your install runs, whether it is a pre-release and when it came out. **What's new in Kaeso** there shows that release's notes again.

**Details for a bug report** lists the version, the console's own version, and your browser and system; instance admins also see how Kaeso was installed. **Copy details** copies them for an issue, and **Report a problem** opens Kaeso's issue form on GitHub. Instance admins also see how updates install, when Kaeso last updated, when the next update window opens, and whether a release waits for them. With manual updates, **Open Updates** leads to **Instance** › **Updates** to install a waiting release.

The page ends with links to the website, the documentation, the changelog and the source code, and to the license, notices and security policy.

## Next steps

- [Provider keys](provider-keys.md): Connect your keys for model providers, and choose which projects use each one.
- [Models and aliases](models-and-aliases.md): Choose the models a project may call, and give them names of your own.
- [Aliases and model names](aliases.md): Give models names of your own, with routes, fallbacks and model lines.
- [API keys](api-keys.md): Create keys for apps and scripts, limit them, and turn them off.
- [Limits and budgets](limits-and-budgets.md): Cap the requests, tokens and spending of a project, a member or a key.
- [Request logs](request-logs.md): Find any request, export logs, and choose what is kept.
- [Read a request](read-a-request.md): See what a request sent and got back, where its time and cost went, and how it used the cache.
- [Keep, export and delete logs](log-retention.md): Choose what is kept and for how long, export logs and delete them.
- [Playground](playground.md): Compare up to four models side by side.
- [Guardrails](guardrails.md): Have services of your own check requests before a model gets them, and the replies before apps do.
- [Prompts](prompts.md): Keep a project's prompts in versions and label the one apps get.
- [Datasets](datasets.md): Collect test requests with what a good reply holds, by hand, from a file or from the request log.
- [Evals](evals.md): Send a dataset to models and prompt versions and compare how their replies score.
- [Response cache](response-cache.md): Answer repeated identical requests from a stored reply.
- [Webhooks](webhooks.md): Send the organization's notices, signed, to on-call tools, chat and scripts.
- [Tools](tools.md): Choose the MCP tools a project's portal offers, decide who may call them, and connect clients.
- [Organization MCP servers](mcp-servers.md): Add the organization's MCP servers, sign in to them and review the tools they change.
- [Custom providers](custom-providers.md): Add a server of your own, such as a self-hosted vLLM or an internal proxy, as a provider.
- [Self-hosted model servers](model-servers.md): See what Kaeso knows about Ollama, vLLM, llama.cpp and other servers, and reach one beside the gateway.
- [Organizations and projects](organizations-and-projects.md): Create organizations and projects, connect single sign-on, and manage their settings.
- [Single sign-on](single-sign-on.md): Connect your identity provider, verify domains, provision members and require single sign-on.
- [Members and roles](members-and-roles.md): Invite people, give them roles and rights, and create service accounts.
- [Read and share usage](share-usage.md): Read requests, tokens and costs over time, and share read-only links with people without an account.
- [Account and language](account.md): Secure your account, and choose your theme and language.
- [Instance administration](instance-administration.md): Manage the users, organizations, settings and updates of the install.
- [Kaeso app for Mac](desktop-app.md): Use the console in a Mac window of its own, and switch between your installs.
- [Kaeso app for Windows and Linux](desktop-app-windows-linux.md): Use the console in a window of its own on Windows or Linux, and switch between your installs.

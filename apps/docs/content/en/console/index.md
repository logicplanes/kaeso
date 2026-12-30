---
title: Guides
description: Connect providers, add models, hand out keys, set limits and follow every request, mostly from the console.
order: 2
---

Each guide covers one job, from connecting a provider to reading a request's log. Most of them happen in the console, the web interface at your install's domain, such as `https://kaeso.example.com`. Sign in with your email address; [sign-in and single sign-on](../self-hosting/sign-in.md) explains what the sign-in page offers.

The guides follow the order a new team needs them: providers, models and keys first, then limits and logs, then the tools for quality and teams.

## Find your way around the console

The sidebar has two parts. The narrow rail leads to the console's areas: **Home** for the organization, **Project** for the project you were in last, and **Settings** for your account, the organization and the instance. Each opens where you left it. The organization's picture at the top switches organization, and **Search** under it opens the command palette. At the foot are the documentation and your picture, whose menu leads to **Settings**, too, and signs you out.

The panel beside it lists the pages of the area you are in; rest the pointer on another area to see its pages without leaving yours. **Home** holds the organization's own pages and its projects. With more than 20 projects, it lists the five you opened last in this browser, and all of them behind **All projects**. A project's pages come in three groups: the ones for daily work first, then **Gateway** for what the project serves, and **Administration** for its members, audit log and settings. The project's name above them switches to another project and keeps the page. **Settings** is one list with a search over it: your account's pages first, then the organization's under its name, then the instance's for instance admins. A search such as `instance updates` finds a page by whose it is, too. The **+** beside a heading creates what belongs under it.

**Recent** lists the keys, models, members, service accounts and requests you opened last. The menu behind a project's or an entry's **…**, or a right click, pins it to the top or copies its link.

A small mark beside a page says that something there needs you, and its tooltip says what: a budget over 90% used, one of your keys about to expire, a provider account that is signed out, or a new version for instance admins.

Click the area you are in, or press `[`, to hide the panel or show it again; while it is hidden, resting on an area brings its pages over the page. Drag the panel's edge to resize it, and double-click it for the usual width. ⌥1 to ⌥3, or Alt+1 to Alt+3, open the areas, except in a browser on Linux, where those keys change its tabs. In a window under 1,080 pixels the panel starts hidden, and under 960 it only ever opens over the page: with the button before the page's name, `[` or a click on the area you are in. Choose a page, click beside it or press Escape, and it goes. On a tablet, tap an area to see its pages and tap it again to open it. What the sidebar lists depends on your [rights](members-and-roles.md).

On a phone, the button at the top left opens the same pages as a menu that fills the screen. The areas stand at its foot, with **Help**, and the field at the top finds what the command palette finds. **Settings** ends with **Sign out**. Press the project's name to see what you opened last, your other projects and your organizations. Swipe to the left, or go back, to close the menu.

A page's main button at the top is round there and shows only its picture, such as **+** for **Create key**. Several others stand behind **…**.

Press ⌘K, or Ctrl+K, to search pages, keys, models and members, to create things, or to switch organization or project. It opens with what you used last. Paste a request's id, `req_…` from its `kaeso-request-id` header, to open it in the current project's request log.

Type the first letters, a word with a mistake in it, or another word for the page: `budget` finds **Limits**. The arrow keys choose a row, Enter opens it, and Backspace in an empty field leads back from a list such as **Switch project**. The last row searches this documentation for what you typed.

When no field has focus, single keys work too, such as `c` to create on the current page or `g` `k` to go to API keys. Every page of a project has its own `g` key, such as `g` `y` for the playground. Press `?` to list every shortcut that works where you are, with the keys of the request logs, tool calls and route editor.

![The command palette open in the middle of a project's overview, with what was opened last, what can be created and where to go](images/command-palette.webp "The command palette starts with what you opened last; type to search pages, keys, models and members.")

A list, such as API keys or members, is a single Tab stop. Move between its rows with the arrow keys or `j` and `k`, and open one with Enter.

## See the version and what's new

**About**, the last page of the settings, is open to everyone. It names the version your install runs, which opens the release's notes, and leads to the license with the third-party notices, this documentation and the source code. **Report a problem** shows the version, how Kaeso is installed (to instance admins) and your browser: **Open GitHub** starts a report with them filled in, and **Copy details** copies them. Whether Kaeso is up to date stands in **Settings** › **Instance** › **Updates**.

**Something not right?** says in one line which Kaeso you use and with which browser and system; instance admins also see how Kaeso was installed. Press the line to read all of it, with the console's own version. **Copy details** copies it for an issue, and **Report a problem** opens Kaeso's issue form on GitHub. When the console is of another version than the gateway, the page says so and asks you to reload it.

The page ends with links to the documentation, the changelog, the website and the source code, and to the license, notices and security policy.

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
- [Kaeso app for Mac](desktop-app.md): Use the console in a Mac window of its own, run a Kaeso on your Mac, and switch between your installs.
- [Kaeso app for Windows and Linux](desktop-app-windows-linux.md): Use the console in a window of its own on Windows or Linux, and switch between your installs.

---
title: Read and share usage
description: Read requests, tokens and costs on the overviews and analytics, and share read-only links with people who have no account.
order: 23
---

Read what the organization and its projects use, and share it with people who have no account.

## Read usage

The organization's **Overview** is its home and says how it is doing right now. The newest release stands above it until you close it.

- **Today.** The large dial is today in the instance's time zone, midnight at the top: each stroke is a quarter of an hour, as long as its requests, its outer end red where requests failed. The thin line and the faint strokes are a usual day, the median of the last four of the same weekday. While Kaeso knows fewer than two of them, only the figure is compared, with the last seven days. Point at a stroke, or use the arrow keys, to read it; the projects show the same hour. On the days the clocks change, the dial has 23 or 25 hours, and the hour that comes twice is there twice. The two small dials are today's cost and failed requests; press one to swap it with the large one.
- **What needs you.** The most urgent things first, each a press from where it is solved: a provider refuses a key, requests failed for an hour or more, a budget runs out, a model shuts down, a model line has a new model, an MCP server changed its tools or is signed out, an API key expires, a webhook was turned off. When nothing waits, it says what is in order.
- **The month.** The stair is what the month has cost so far, and after three days where it leads at the pace of the last seven. The dotted line is the month's budget; if it won't last, the tile says until when it does.
- **Projects by the hour.** Each project's day, a field an hour: the fuller, the busier, and red as much of it as failed. An organization with one project shows its models here.

![An organization's Overview with today as a dial, what needs somebody, the month's cost and every project hour by hour](images/overview.webp "Overview: today against a usual day, what needs you, the month and the projects.")

A project's **Overview** shows the same for one project, with its models by the hour; a model leads to its requests of today. Before the first request, the overview names the next step: a provider key and a project, then models, an API key and the command that sends the first request. Without the right to see costs it counts tokens and requests, and without the right to see usage it shows only what needs you.

**Analytics** shows cost, requests, tokens or failed requests for a period you choose, from today to all time, as tiles. Each tile is a project, as large as its part of the sum, and is cut into the models it used; a project's own **Analytics** begins with its models. Beside the sum stand its change against the time before, who made most of the difference and what a request cost, or for tokens how much came from the cache, and for failed requests their share and the main kind. A field that grew clearly faster than the whole is filled in, blue or, for failed requests, red; one that fell far behind is only outlined. What is too small for a tile stands in one line below the others.

The time before lies whole weeks back, so weekdays meet weekdays: five weeks for the last 30 days, a week for the last 7 days, and the same hours a week earlier for today. A long period is compared with the year before, and all time with nothing. Only whole days are compared; a day that is still running is drawn lighter. Days, weeks and months are those of the instance's [time zone](instance-administration.md), and on the days the clocks change a day has 23 or 25 hours. After an update to this version, or a change of the zone, Kaeso counts the last three months again in the background, and Analytics shows the days from before until it is done. Older days stay as they were counted; where a period reaches back to them, a line under the board says until when they are UTC days. In the days counted again, what each provider key paid for and each format and media carried is divided in proportion around midnight, as Kaeso keeps these by day only.

![A project's Analytics with its models as tiles, each as large as what it cost, above the days of the period](images/analytics.webp "Analytics: each tile is as large as its part of the sum, and the days stand below.")

- **Open a tile.** Press it, and it takes the whole page. Choose there what it's split into, such as the members or keys of a project. With the right to read the request log, a field of an opened project leads to its requests, with the same filters and days, and **All requests** at the top to everything the tile counts.
- **Look at one day.** Point at a day, hour, week or month in the strip below the tiles, and every tile shows that one. Press it to keep it, and again to let it go; the arrow keys and Enter do the same.
- **Look back.** Press **five weeks earlier**, or whichever time the sentence names, to see the page as it was then.
- **Split by something else.** The tabs split by project, model, member and provider. **More** has provider keys, routes, apps, repositories and branches, in a project its API keys and sources too, and where you look at failed requests the kinds of failure. **Tools** there opens a project's tools with their calls of the last seven days, or the organization's MCP servers. You see only what your rights show you.
- **Read exact figures.** **View as list** has a row each, with its share and change, cost in all and per request, requests, tokens, failed requests and the error rate, the input read from the cache, and the median and 95th percentile of the response time. A column's header sorts the rows. Beyond the twenty largest, the last row holds the others together. Where not all columns have room, those of the figure you chose stay; a phone shows them in a second line. **Export** saves the rows with every column as CSV, made in your browser.

Apps, repositories, branches, kinds of failure and response times are read from the request log and reach back up to 90 days, or as long as the log is kept. An app is [named from its user agent](request-logs.md#see-which-client-sent-a-request), and a [repository or branch](request-logs.md#see-the-repository-and-branch) is where a coding tool worked. A route is the app's format, the format Kaeso sent to the provider, and the provider; the same model can hit the cache through one route and never through another, so the **Cache** column of **Routes** shows where caching fails. Requests from before Kaeso recorded routes show as **Route not recorded**. **Provider keys** splits by the key each request was last sent with, and **No provider key** holds those sent without one.

Seeing usage needs the right **View org usage**, and seeing cost **View org costs**. **Share** makes a read-only link to the page for people without an account ([what you can share](#what-you-can-share)). Cost is in the organization's currency, at each day's ECB rate ([currencies](../concepts/currencies.md)).

## What you can share

A shared link shows the numbers of one page to people without a Kaeso account, such as finance or a manager. It stays current, or keeps the numbers of the day it was made, and stops working when it expires or you revoke it.

The **Share** button is where each view is shown:

| Shared | Where | What the link shows |
| --- | --- | --- |
| Analytics | **Analytics** of the organization or a project | How much was used in the period and how that changed, day by day, and the usage by project, model, key, member, provider and app; an organization's also which project uses which model |
| Member stats | A member's sheet under **Settings** › your organization › **Members** | One member's cost, requests, tokens and failed requests, day by day, by project, model and app |
| Budget status | A project's **Limits** | The project's limits and budgets with what they used and where they are heading |
| Project summary | A project's **Overview** | The last 30 days: cost, requests, tokens and failed requests, day by day, by model |

Request logs are never shared: they can hold prompts and replies. Nor are keys, members' addresses or ids.

## Share a page

Press **Share** where the page is. The window draws the page the other person gets, and every choice shows in it at once. **Copy link** makes the link and copies its address in one press; pressing it again copies the same address, until you choose something else. **Email** opens a message with the link, what it shows and how long it works, and on a device with a share menu another button hands the link to the app you pick there.

![The window Share a read-only page: the page drawn small on the left, on the right who can open it, how long it works and whether it shows costs, and the button Copy link](images/share-window.webp "Share: what you choose shows in the small page at once.")

Three choices are in view:

- **Who can open it**: **Members of this organization**, once they are signed in, or **Anyone with the link**, where the organization allows it.
- **How long it works**: 1, 7, 30 or 90 days, or **No end date**, within the organization's longest expiry.
- **Show what it cost**: off by default, and offered only when you can see costs.

The rest is under **Title, names and more**:

- **Title**, which the page shows. It names the project, organization or member unless you hide that name.
- **What it shows**: the parts of an Analytics or member page, such as **Members** or **Providers**. A part you leave out isn't on the page, on paper or in its CSV. With both **Projects** and **Models** on, the page shows which project uses which model.
- **Names it shows**: the names of members, keys and projects, and the organization's name with its picture. Members, keys and projects left out show as *Member 1*, *Key 2* and so on, by the number of requests. A member whose name holds an email address always shows as a number.
- **Numbers**: the last days, up to date whenever the page is opened, or this period as it is now, which no longer changes.

A link never shows more than its maker can see. Each time it is opened, Kaeso checks that the maker is still a member with the right to share and to see what the link shows. A link whose maker left, or lost those rights, stops working; one whose maker lost the right to see costs keeps working without them.

## The shared page

The page opens at `https://kaeso.example.com/share/…` in the viewer's language and light or dark mode, on a phone or a computer. It is written for people who don't know Kaeso. The sum leads, with a sentence on how it changed and who made most of the difference, and what the figure counts. Under it a board shows where the usage went: each tile is as large as its share, and a tile in full blue grew the most. Pressing a tile opens it, pointing at a day shows the board on that day, and a list shows the same in rows. It says when the numbers were counted, and at its foot until when it can be viewed.

![A shared page titled Northwind Labs usage: its cost, a board of projects cut into their models, and the period's days under it](images/shared-page.webp "A shared page, as somebody without an account sees it.")

**CSV** saves its rows as a file, and **Print** puts the page on paper or in a PDF, always in light. The printed page also lists each part in rows, as nothing opens on paper, and gives its time in the instance's time zone. The page has no links into the console, and search engines are asked not to index it. A small **Made with Kaeso** mark sits at its foot, which an instance admin can turn off.

Chats and posts show a picture of the page: its title, its main figure, how that changed, and the two largest projects, or else models, beside all others. It never says which project uses which model. The picture of a link for members says only that, without a title or a number. Its words are English, or German when the link's maker uses Kaeso in German.

A link that expired or was revoked says so to whoever has its address.

## Manage links

The window of **Share** lists the links to the same page, and **Settings** › your organization › **Shared links** all that still work, by who can open them, with their maker, how often they were opened, when last and until when they work. On both you can:

- **Copy** the address again. Kaeso keeps it encrypted with the [master key](../self-hosting/backups.md); a link made before Kaeso kept addresses, or whose master key is gone, can't be copied and takes a new address instead.
- **Change** a link: its title, names, costs, days, audience and expiry. The address stays, so whoever has it sees the change the next time they open it. A link can only be widened, or made to work longer, within what both its maker and you see. A link from before Kaeso showed which project uses which model, and each member's and key's usage day by day, shows only their sums until it is changed or gets a new address, and the window says so first. One from then with fixed numbers keeps to sums until it takes new ones.
- Give it a **New address**, when the old one reached the wrong person. The old one stops working at once.
- **Revoke** it. It stops working at once, and Kaeso deletes its address.

Without `usage.share.manage` you see and manage only your own links. With it, copying somebody else's link or giving it a new address needs a [recent sign-in](../self-hosting/sign-in.md#recent-sign-ins) and the rights to see what the link shows.

Under **Settings** › your organization › **Security**, **Shared links** sets **Allow shared links** (**Off**, **Members only** or **Anyone with the link**) and the **Longest expiry**. Tightening the policy applies to links made before: with **Off** they stop working, and with **Members only** they need a member's sign-in that meets the organization's sign-in rules, such as two-factor authentication or single sign-on. Instance admins can turn shared links off for the whole install ([instance administration](instance-administration.md#change-install-settings)).

Making, opening, copying, changing and revoking a link are in the audit log, without its address. Holders of `usage.share.manage` get an email when someone shares a link or opens one up from members to anyone, and the organization's webhooks for **Security settings changed** get a `share.created` event ([webhooks](webhooks.md)).

## Rights

| Right | Allows |
| --- | --- |
| `usage.share` | Share what you can see, and copy, change and revoke your own links. Owners, admins, billing, developers and members hold it |
| `usage.share.manage` | See, change and revoke every link, copy those whose numbers you see, and set the policy. Owners and admins hold it |

Sharing an organization's Analytics needs `usage.org.view`, a project's Analytics or summary `usage.view` in it, and its budgets `limits.view`. Sharing someone else's stats needs `usage.org.view`; your own need nothing more. Showing costs needs `costs.org.view` or `costs.view`.

On the Platform API, `POST /platform/v1/orgs/{org}/shared-links` makes a link, `GET` lists them, and on `…/shared-links/{link}` `PATCH` changes one and `DELETE` revokes it. Its address comes only with the answer that makes it; only the console copies it again ([Platform API](../api/platform-api.md)). Agents connected to Kaeso's MCP server get the same as tools ([MCP server](../api/mcp.md)).

## Next steps

- [Organizations and projects](organizations-and-projects.md): Read what Analytics shows before you share it.
- [Members and roles](members-and-roles.md): Give or take the rights to share.
- [Webhooks](webhooks.md): Send new shared links to a chat or an on-call tool.

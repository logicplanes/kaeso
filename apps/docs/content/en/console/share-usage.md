---
title: Read and share usage
description: Read requests, tokens and costs on the overviews and analytics, and share read-only links with people who have no account.
order: 23
---

Read what the organization and its projects use, and share it with people who have no account.

## Read usage

The organization's **Overview** is its home. It leads with the release Kaeso runs, then shows requests, tokens, error rate and, with the right to see costs, cost over the last 7, 14 or 30 days. Each figure has its change against the days before, counted over whole days without today, once usage reaches back that far and those days had at least 100 requests. Kaeso keeps your period and figure in the address and remembers them on this device. The figure you choose is drawn by day and ranks the projects below it. Beside them stand the cache hits and, with the same right, the month's spend by project. A project has one colour in its tile, the sidebar and every chart; a project with a picture takes the colour nearest to it. Below are the recent changes, provider keys, MCP servers, members and the newest models in the catalogue. The chart's title opens **Analytics** at that metric and period.

**Analytics** shows requests, tokens, cost, errors and tool calls for a period you choose, from today to all time, and compares each total with the period before it, except for today, which isn't over yet, and all time. The totals lead, and the one you choose is charted against the period before, drawn as a dashed line: by the hour for a day or two when request logs are on, by UTC day up to a quarter, by week up to two years and by month beyond. Under the chart are the five projects and models with the most of that total, each with its share and its change. **Reliability** shows the failed requests, their kinds and the slowest hours. **Cost and efficiency**, named **Efficiency** without the right to see costs, shows the cache hit and the tokens a request uses, and with that right the month's forecast and the cost by project. The kinds of failure and the slowest hours come from the request logs, for periods of up to 62 days. A day, week or month that is still running is drawn dashed or lighter, and its tooltip says "so far". **Projects**, **Models** and **Members** break the period down one row each, with its share, what grew and what shrank, its error rate, tokens, cache hits and cost. **Provider keys** does so by the key that paid: the provider key each request was last sent with, and **No provider** for requests sent to none. Seeing usage needs the right **View org usage**, and seeing cost **View org costs**. **Share** makes a read-only link to the page for people without an account ([share usage](share-usage.md)). Cost is in the organization's currency, at each day's ECB rate ([currencies](../concepts/currencies.md)).

![A project's Analytics with the totals of the period above a chart of requests by day](images/analytics.webp "Analytics: the period's totals, then the chosen metric day by day.")

A project's **Overview** shows the same figures for one project, its latest requests as they arrive, its models by the chosen figure, its keys by last use, its limits with what is used, its members and its recent changes. A new project names its next step there: its models, a key, then the first request. Except on a phone, each of the latest requests names the key, the Playground or the [source](../sources/index.md) it came from. Its **Analytics** shows the same as the organization's for one project, with **Models**, **Keys** and **Members**, the project's spend budget beside the forecast, and **Breakdown** by time, route, client, repository, branch or source. A row of a list opens the request logs of the period with that model, key or kind of failure.

![A project's Overview with four figures of the last 14 days above a chart of its requests by day](images/overview.webp "A project's Overview: the figure you choose is drawn by day.")

A route is the app's format, the format Kaeso sent to the provider, and the provider. Its breakdown has a **Cache hit** column: the share of the input read from the prompt cache. The same model can hit the cache through one route and never through another, so **By route** shows where caching fails. Requests from before Kaeso recorded routes show as **Route not recorded**.

**By client** splits a project's usage by the client app that sent it, [named from its user agent](request-logs.md#see-which-client-sent-a-request): coding tools, SDKs, HTTP libraries and more, any other as **Other client**, and requests without a user agent apart. The ranking shows the five largest and adds up the rest. It reads the request logs, so it's offered for periods of up to 62 days, and a client's row opens its requests. **By repository** and **By branch** split usage by the repository and branch a coding tool worked in, the same way ([repository and branch](request-logs.md#see-the-repository-and-branch)).

The **Media** column, which needs a wide window and is always in the CSV of usage with media requests, holds the images made, the characters spoken, the length of audio made or transcribed, and the videos made with their length. A group whose requests had no known price shows its cost as **Unknown**; one where only some had none shows its cost with how many requests are unknown.

A breakdown leads with the period's requests, tokens, cost or error rate, whichever you choose. It ranks the five largest rows, each with its share, and by failed requests for the error rate. By day, week or month the table stands alone, and choosing a figure orders the days by it. Where the period before is counted the same way, a row also shows its change. The table under it lists every row in the same order, and days, weeks and months newest first.

The table has the same columns under **Projects**, **Models**, **Keys**, **Members** and every breakdown: the requests with their change and share, how many failed and the error rate, the tokens in all and per request, the cache hit, the cost in all and per request, and media. By client, repository or branch it has no change, and by day, week or month neither change nor share. Where not all of them have room, whole columns leave, the least asked for first; a phone shows the name, the cost and the figure you chose, and by route the cache hit in place of the cost. A column's header sorts the rows, with what isn't known last, and **Download CSV** saves every row with every column, in the order shown, with each row's id next to its name; the file is made in your browser. In a project's breakdown, a row opens the requests it counts in the request logs, in the period's UTC days: a day, week or month opens its own days; any other row opens its requests. So do the rows of **Models**, **Keys** and **Members**, and the **Playground** row under **Keys** opens the Playground's. A route that wasn't recorded opens nothing. Rows open only for someone who may read the request logs.

## What you can share

A shared link shows the numbers of one page to people without a Kaeso account, such as finance or a manager. It stays current, or keeps the numbers of the day it was made, and stops working when it expires or you revoke it.

The **Share** button is where each view is shown:

| Shared | Where | What the link shows |
| --- | --- | --- |
| Analytics | **Analytics** of the organization or a project | The totals of the period, the chart of the metric you choose against the days before, and the usage by project, model, key, member, route and client |
| Member stats | A member's sheet under **Settings** › your organization › **Members** | One member's requests, tokens, cost, cache hits and trend, by model and project |
| Budget status | A project's **Limits** | The project's limits and budgets with what they used and where they are heading |
| Project summary | A project's **Overview** | The period the overview shows: requests, cost, error rate and top models |

Request logs are never shared: they can hold prompts and replies. Nor are keys, members' addresses or ids.

## Choose what a link shows

The dialog of **Share** sets:

- **Title**, which the page shows. It names the project, organization or member unless you hide that name.
- **Numbers.** **Live** shows the last days whenever the link is opened, as many as the page's period. **Snapshot** keeps the period's numbers as they are now.
- **It also shows**: costs, off by default and offered only when you can see them, and member names, key names and project names. Names left out show as *Member 1*, *Key 2* and so on, by the number of requests.
- **Who can open it**: **Members of this organization**, once they are signed in, or **Anyone with the link**, where the organization allows it.
- **Expires** after 1, 7, 30 or 90 days, or never, within the organization's longest expiry.

The link is shown once. Kaeso keeps only its hash, so copy it before you close the dialog.

A link never shows more than its maker can see. Each time it is opened, Kaeso checks that the maker is still a member with the right to share and to see what the link shows. A link whose maker left, or lost those rights, stops working; one whose maker lost the right to see costs keeps working without them.

## The shared page

The page opens at `https://kaeso.example.com/share/…` in the viewer's language and light or dark mode, on a phone or a computer. It has no links into the console, and search engines are asked not to index it. Chats and posts show a preview image of the chart. A small **Made with Kaeso** mark sits at its foot, which an instance admin can turn off.

## Manage links

**Settings** › your organization › **Shared links** lists the links that still work, with their audience, maker, views, last opening and expiry. **Revoke** stops a link at once. Without `usage.share.manage` you see and revoke only your own links.

Under **Settings** › your organization › **Security**, **Shared links** sets **Allow shared links** (**Off**, **Members only** or **Anyone with the link**) and the **Longest expiry**. Tightening the policy applies to links made before: with **Off** they stop working, and with **Members only** they need a member's sign-in that meets the organization's sign-in rules, such as two-factor authentication or single sign-on. Instance admins can turn shared links off for the whole install ([instance administration](instance-administration.md#change-install-settings)).

Making, opening and revoking a link are in the audit log. Holders of `usage.share.manage` get an email when someone shares a link, and the organization's webhooks for **Security settings changed** get a `share.created` event ([webhooks](webhooks.md)).

## Rights

| Right | Allows |
| --- | --- |
| `usage.share` | Share what you can see and revoke your own links. Owners, admins, billing, developers and members hold it |
| `usage.share.manage` | See and revoke every link, and set the policy. Owners and admins hold it |

Sharing an organization's Analytics needs `usage.org.view`, a project's Analytics or summary `usage.view` in it, and its budgets `limits.view`. Sharing someone else's stats needs `usage.org.view`; your own need nothing more. Showing costs needs `costs.org.view` or `costs.view`.

On the Platform API, `POST /platform/v1/orgs/{org}/shared-links` makes a link, `GET` lists them and `DELETE …/shared-links/{link}` revokes one ([Platform API](../api/platform-api.md)). Agents connected to Kaeso's MCP server get the same as tools ([MCP server](../api/mcp.md)).

## Next steps

- [Organizations and projects](organizations-and-projects.md): Read what Analytics shows before you share it.
- [Members and roles](members-and-roles.md): Give or take the rights to share.
- [Webhooks](webhooks.md): Send new shared links to a chat or an on-call tool.

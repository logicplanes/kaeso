---
title: Agent protection
description: Brake coding agents that loop, keep failing or stall, stop a session, and hear of usage spikes.
order: 5
---

Coding agents run on their own for hours, so a stuck one can spend a lot before anyone looks. Kaeso watches each agent session for loops and stalls, lets the people of a project stop a session at once, and tells them when usage spikes. [Limits and budgets](limits-and-budgets.md#agent-sessions) cap what each session may use.

## Rules

**Agent protection** on a project's **Limits** page watches each agent session, the requests a client names with a session id such as Claude Code's, and acts when one of its rules trips:

- **Repeated steps**: the same tool calls with the same arguments got the same results, request after request.
- **Repeated errors**: the same error a retry can't fix, or the same failed tool results, request after request.
- **Replies that add nothing**: empty replies, or the same reply as the one before, each within two minutes of the request before.
- **Bursts**: far more requests in a minute than the session's own busy minutes of the half hour before.

Each rule is off, or **Alert** (tells those who receive the **Agent sessions** notice, and sends the webhook event `agent_session.tripped`), **Slow down** (for 10 minutes, each of the session's requests waits a few seconds first, 10 unless you choose otherwise) or **Stop** (refuses them with status 429, "Session stopped: …; start a new session.", until someone resumes the session; the request log marks them **Session stopped**). **Use recommended** sets what Kaeso measured against long sessions of coding agents: stop after 8 repeats or 6 errors in a row, alert after 8 stalls, slow at 60 requests in a minute that are also 5 times the session's usual minute. Polling the same command for new output, short retries and quiet hours don't trip them. Requests without a session id are never watched, and neither are those a [source](../sources/index.md) reports: they never pass through Kaeso, so it can't slow down or stop them.

The request log marks a request that tripped a rule, and filters by it. Changing the rules needs the right to manage the project's limits, and the audit log keeps each change.

## Stop a session

**Stop session** in the session view, or on a running request of a session that an app sent through the API, stops it at once: its running requests end, a waiting reply with status 429 and a stream with the format's error event, and every later request of the session is refused with "Session stopped: Ada stopped it; start a new session." Choose how long: until someone resumes it (at most 7 days), or for some minutes, hours or a day. **Resume** lets it go on, and lifts a rule's stop or slow-down too. Every key and member that sends the session's id in this project is stopped; other sessions and projects go on. The request log marks the requests a stop ended or refused **Session stopped** (error kind `session_stopped`). Stopping needs the right `sessions.stop`, which a project's admins have, and the audit log keeps each stop and resume. The API, the management MCP server and `kaeso session stop|resume` do the same.

A stop reaches only the requests that go through Kaeso. A session whose requests a [source](../sources/index.md) only reports, such as Claude Code calling Anthropic itself, can't be stopped: in place of **Stop session** the session view says that Kaeso sees the session but doesn't carry its requests, and the API refuses the stop with 409 `session_not_carried`. Kaeso asks again at every stop, among the session's running requests and the last 30 days of the request log, so the session can be stopped once its agent sends a request through Kaeso. In a session with both, the stop ends and refuses the requests through Kaeso, and the dialog says that the reported ones go on. A hold on such a session from before can still be lifted with **Resume**. An install without request logs takes every stop, as Kaeso can't look.

## Usage spikes

Each quarter hour, Kaeso compares the hour that just ended of every organization, project, member and key with what it usually does in that hour, and the **Usage spikes** notice and the webhook event `usage.spike` tell those who manage the limits there, and the key's owner, when it is far above:

- **The usual hour** is the larger of two medians: the same hour on each of the seven days before, which knows a working day from a night, and the 24 hours before, which knows this week from the ones before, or the same hour a week before, for work that runs on one day a week. One busy day or hour doesn't move a median.
- **A spike** is at least three times the usual and above a floor, by at least the floor: 10 USD of spend, 2 million tokens, 1,000 requests or 100 failed requests in an hour. A project that went from 2 requests to 9 hasn't spiked.
- **One alert per spike.** Spend, tokens and requests rise together and alert once, spend first; failed requests alert apart. While a key or member spikes, its project and organization don't alert for the same rise. A spike that goes on alerts again only after two quiet hours.
- A project or key made less than a day before has no usual yet, so its first busy day is no spike. One made earlier that was quiet all week spikes from nothing.

The notice names how much more than usual, and opens the request log of the last hour, narrowed to the key or member and to failed requests for errors, or the organization's usage for an organization's spike. Spikes read the usage Kaeso keeps by quarter hour anyway, the requests [sources](../sources/index.md) report included; requests pay nothing for them. A spike only alerts: it slows down or stops nothing.

## Next steps

- [Limits and budgets](limits-and-budgets.md#agent-sessions): Cap the spend, tool calls and minutes of each session.
- [Request logs](request-logs.md#follow-a-session): Follow a session and see which request tripped a rule.
- [Webhooks](webhooks.md): Send `agent_session.tripped` and `usage.spike` to your own tools.

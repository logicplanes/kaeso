---
title: API keys
description: Create keys for apps and scripts, limit what they can do, and turn them off.
order: 4
---

Give each app and script its own API key, and limit what it may call and spend. A key belongs to a member or a service account in one project, and acts with their rights there. Its own model access and limits can narrow it further.

![The API keys page of a project, listing each key with its owner, its cost of the last 30 days, its expiry and when it was last used](images/api-keys.webp "API keys: every key of the project, with its owner and its last use.")

## Create a key

1. On a project's **API keys** page, choose **Create key**.
2. Give the key a **Name**, such as `checkout-web`. Request logs and alerts show it. Under **For**, choose yourself or a service account of the project.
3. **It can call**: check **Models** for apps that call models, **Platform API** for scripts that manage the project, or both. **Tools** adds the project's tools through its MCP portal. A key needs Models or Platform API.
4. **Expires**: choose 1, 7, 30 or 90 days, **On a date**, or **Never**. A key with a date stops at the start of that day in the instance's time zone.
5. **Models and limits**, optional: choose the models the key may call and set [limits](limits-and-budgets.md) of its own. A model marked [Unavailable](models-and-aliases.md) is greyed out, because the provider doesn't serve it to the project's key. Without them, the key may call what its owner may, within its owner's and the project's limits.

**Key created** then shows the key and a sample request that uses it. A key is `sk-kso-` followed by 48 letters and digits, and afterwards the console shows only its first and last characters.

> [!IMPORTANT]
> Copy the key before you close the dialog. Kaeso keeps only a hash of it and can't show it again. If you haven't copied it, the console asks before it closes.

The default expiry is 90 days, or the longest choice allowed. When the organization or the project sets a maximum key lifetime, longer choices and **Never** are hidden.

Creating a key needs these rights:

| To create                  | Right                                                                                              |
| -------------------------- | -------------------------------------------------------------------------------------------------- |
| Your own keys              | **Create own keys**                                                                                |
| A service account's keys   | **Create service account keys**                                                                    |
| Another member's keys      | **Create keys for members**; see [create a key for a member](#create-a-key-for-a-member)            |
| A key with platform access | Also **Give keys platform access**, a console session and a recent sign-in; a key can't create one |

Give each app and each environment its own key. Its usage, logs and limits are then its own, and turning it off affects nothing else.

## Create a key for a member

A project admin can set up a key for another member, for example when onboarding them. The key is the member's own: it acts with their rights, counts against their limits and shows them as its owner. **Created** on the key names the person who set it up.

1. On the project's **API keys** page, choose **Create key** and, under **For**, the member. In a member's sheet under **Members**, **Create key** starts with that member.
2. **Who sees the secret**: keep **Only the member**, or choose **You, now**.
3. Choose when the key **Expires**.
4. **Models and limits**, optional: the list holds the models both you and the member may call. Without a choice, the key keeps to those models as they are today.

With **Only the member**, no key exists yet. The member finds it under **Keys waiting for you**, on the project's **API keys** page and under **Settings** › **Account** › **API keys**, and chooses **Claim key** within 7 days. Kaeso then creates the key and shows its secret once, to them alone. Claiming fails when the member has left or been deactivated, or when you no longer hold the right.

With **You, now**, the console shows you the secret once, and you pass it on. This needs a console session, a recent sign-in and `api.request` of your own, since the secret calls models; without it the console offers **Only the member** alone.

> [!WARNING]
> A secret you see acts as the member. Send it over a channel only they read, or keep **Only the member**.

A member's key calls models only: it never has platform access or tools. **Provisioned keys** on the **API keys** page and in the member's sheet lists what was set up and whether it waits, was claimed, was revoked or expired. **Revoke** ends a waiting one.

The member gets an email in both cases, without the secret. Setting up a key for a member needs **Create keys for members**, which the project's admins hold. The member needs no **Create own keys**, only the right to call models. No one, with any right, can read the secret of a key that exists.

## Find and change a key

**Active** lists the keys that work, **Archived** the archived ones, and **All** every key, disabled and expired ones too. **Whose keys**, above the list, shows one member's or service account's keys.

The page lists everyone's keys with the right **View all keys**. With only **Create own keys** or **Manage own keys** it lists your own keys in the project.

The search field finds keys by name or by the part of the key the list shows, and **Sort** orders them by **Name**, **Last used** or **Expires soonest**. Press `/` to search. Your own keys under **Settings** › **Account** › **API keys** have the same search and sort.

With the right to see usage, each key also shows its requests of the last 30 days, and with the right to see costs what they cost. These figures show in a window at least 1,280 pixels wide; from 1,440 pixels a line of the last 14 days joins them. On a phone each key shows its cost, or its requests without the right to see costs, and a key that expires within 14 days says so in place of its last use.

Choose a key to open its sheet. It shows whom the key belongs to, its access, who created it and when, its expiry, its last use and its id. With the right **Manage limits**, you can change its **Models** and **Limits** there at any time. **See requests** opens the [request logs](request-logs.md) filtered to the key, and **History** the project's [audit log](organizations-and-projects.md#read-the-audit-log) filtered to it, each for someone who may read it.

## Rotate a key

Rotating replaces a key with a new one that has the same name, owner, access, models and limits. The old key keeps working for a grace period you choose, so you can move your apps over without failed requests. Rotate keys on a schedule, or at once when one may have leaked.

1. In the menu of the key's sheet, choose **Rotate**.
2. **The old key stops**: choose **Immediately**, **After 1 hour**, **After 24 hours** or **After 7 days**.
3. **The new key expires**: the choices are the same as when you create a key.

**Key rotated** then shows the new key once, like **Key created**. Both keys work until the grace period ends, and then the old key expires. An old key that would expire sooner keeps its own expiry, and Kaeso sends no expiry emails for it.

The old key's sheet shows **Replaced by** and the new key's sheet **Rotated from**, each with a link to the other key. The list shows when a replaced key stops, and request logs and usage name it as replaced, so you can see which apps still send it. Limits on the new key start counting afresh.

Rotating a key needs these rights:

| To rotate                  | Rights                                                                     |
| -------------------------- | -------------------------------------------------------------------------- |
| Your own key               | **Create own keys**, and **Manage own keys** or **Manage all keys**        |
| A service account's key    | **Create service account keys** and **Manage all keys**                    |
| A key with platform access | Also **Give keys platform access**, a console session and a recent sign-in |

Only its owner can rotate a member's key, because the new key acts with the owner's rights. A key that is archived or was rotated already can't be rotated; rotate its replacement instead. Neither can a disabled key, because its replacement would start out enabled; enable it first.

## Turn a key off

Besides **Rotate**, the menu of a key's sheet has three actions:

| Action  | What it does                                                                                                                                                           |
| ------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Disable | The key stops working at once. You can enable it again                                                                                                                 |
| Enable  | A disabled key works again. A key that a person disabled is enabled only by a person, and only its owner's own disable can be undone under **API keys** in the account |
| Archive | The key stops working for good, and its own [limits](limits-and-budgets.md) go with it. Its history stays                                                                                                                      |

**Rename** in the same menu changes the key's name, such as when it moves to another app. Its secret keeps working, and the audit log records the old and the new name. Changing your own keys needs the right **Manage own keys**, and changing anyone's keys **Manage all keys**.

A key also stops working when it expires, when its project is archived, and when its member leaves the project or the organization. Kaeso emails 7 days and 1 day before a key expires. The email goes to the key's owner, or for a service account's key to the project's admins. Anyone can turn these emails off under **Your key expires** in their account's **Notifications**.

**API keys** in your [account](account.md) lists your own keys across every project, where you can disable, enable or archive them. You create new keys in a project.

## Allowed networks

A list of allowed networks limits where keys work from. The organization, a project, a key and a platform key can each hold one, of up to 50 IPv4 or IPv6 networks in CIDR form, such as `203.0.113.0/24` or `2001:db8::/32`. A single address counts as a network of one.

| List         | Where you set it                        | Who sets it                                                                     |
| ------------ | --------------------------------------- | ------------------------------------------------------------------------------- |
| Organization | **Settings** › your organization › **Security** | **Set allowed networks**, from a console session                                |
| Project      | The project's **Settings**              | **Set allowed networks** in the project, from a console session                 |
| Key          | The key's sheet                         | **Manage all keys**                                                             |
| Token entry | The entry's sheet under **Identity provider tokens** | **Manage all keys**, from a console session |
| Platform key | The platform key's details              | **Create platform keys** and every right of the Admin role, from a console session |

A request passes only when the caller's address is inside every list that is set: the organization's, the project's and the key's. A platform key follows the organization's list and its own. An empty list adds no limit of its own.

A list only narrows the lists above it, so Kaeso refuses a network outside them: a project's networks lie inside the organization's, and a key's inside both. The organization can always narrow its own list. What that leaves out of a lower list lets nobody in, and rotating such a key still works.

Changing the organization's, a project's or a platform key's list needs a sign-in from the last 15 minutes. API keys can't change these lists, so a leaked key can't widen where it works. A key with platform access can set the list of a key in its project, and give a key it creates or rotates a list, but only inside its own. A rotated key keeps its list.

Kaeso checks every request a key authenticates: the model API with its files, batches and realtime WebSockets, the Platform API and the MCP portal. A refused request gets a 403 that names the caller's address. The request log records refused model requests, and `kaeso_ip_allowlist_refusals_total` counts every refusal by list ([health and metrics](../self-hosting/monitoring.md)). A changed list applies to the next request on every gateway.

Agents and MCP portal sign-ins hold tokens that work wherever their client runs, as a key does. So they follow the organization's and the project's lists too. An agent's call in an organization or one of its projects, and every call of a portal sign-in, passes only from inside them. A client that reaches Kaeso from its maker's servers, such as Claude on the web, then works only if the lists hold those servers' addresses.

Console sessions aren't checked, so a list never locks anyone out of the console, where it can be changed. Source keys and SCIM tokens aren't checked either. Before you save a list that leaves out your own address, the console asks, because the API keys, agents and portal sign-ins you use from there stop working.

> [!IMPORTANT]
> The list is only as good as `KAESO_TRUSTED_PROXIES`. Kaeso reads the caller's address from `X-Forwarded-For` only when a trusted proxy sends it, and never from `Forwarded` or other headers. Trust too much and a caller can claim any address; trust too little and every caller looks like your proxy ([reverse proxies](../self-hosting/domains-and-tls.md)).

During a rolling update, gateways of an earlier release don't check the lists yet.

## Platform keys

Platform keys are for scripts and infrastructure that manage the whole organization, such as Terraform. A platform key starts with `sk-kso-org-`. It acts with the Admin role's rights in the organization and every project, and never calls models.

1. Open **Settings** › your organization › **Platform keys** and choose **Create platform key**.
2. Say what uses the key, and when it expires. The choices and the organization's maximum key lifetime are the same as for API keys.

Creating a platform key needs the right **Create platform keys**, every right of the Admin role, a console session and a recent sign-in. A role that holds every Admin right counts, whatever it's called; without all of them, **Create platform key**, **Rotate** and editing a key's allowed networks stay disabled and say so. You disable, enable and archive platform keys like API keys, with the right **Disable platform keys**; a platform key that a person disabled is enabled only by a person.

**Rotate** in a platform key's menu works like [rotating an API key](#rotate-a-key) and keeps the key's name. It needs both rights, every right of the Admin role, a console session and a recent sign-in.

Choose a platform key to open its details: who created it and when, when it expires, when it was last used, its id, and the actions of its menu. After a rotation, **Replaced by** and **Rotated from** link the old and the new key, which share a name. A platform key named in the organization's audit log opens the same details.

Kaeso emails 7 days and 1 day before a platform key expires, unless it is disabled, archived or rotated. The email goes to everyone in the organization with **Create platform keys**, and to the key's creator while they are still a member. Anyone can turn these emails off under **A platform key expires** in their account's **Notifications**.

## Next steps

- [Calling models](../get-started/calling-models.md): Send your first request with the new key.
- [Limits and budgets](limits-and-budgets.md): Cap what a key may request and spend.
- [Platform API](../api/platform-api.md): Manage projects, keys and models from scripts.

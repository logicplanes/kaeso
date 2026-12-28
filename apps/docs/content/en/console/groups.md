---
title: Groups
description: Give your identity provider's groups roles in the organization and its projects, from SCIM, sign-ins or by hand.
order: 23
---

Groups bring your identity provider's structure into Kaeso, so you don't rebuild teams by hand. A group arrives through SCIM, through the group claim of a sign-in, or you make it in the console, and it gives its members an organization role and roles in projects. Each group is one object, however it arrives.

## Where groups come from

Open **Settings** › your organization › **Members** › **Groups**. The list shows each group's name, where it comes from, how many people are in it and when it last synced.

| Source | Members come from | Changed in Kaeso |
| --- | --- | --- |
| **From SCIM** | Your identity provider's pushes ([SCIM provisioning](../api/scim.md)) | Nothing; change it at the provider |
| **From sign-ins** | The group claim of each person's last sign-in through single sign-on | Name and identity provider id |
| **Made in Kaeso** | Members you add by hand | Name and members |

A sign-in reads groups once **Security** › **Single sign-on** › **Groups** names the claim that lists them ([single sign-on](single-sign-on.md#roles-and-projects-from-your-providers-groups)). Each value of the claim is a group: Microsoft Entra ID sends group object ids, Okta sends group names. A value no group has yet becomes a group named after it. Each sign-in then sets the person's groups from sign-ins to exactly what the claim lists; a sign-in without the claim changes nothing.

## How SCIM and sign-ins meet

The same group often arrives both ways: SCIM pushes it, and the person's token names it at sign-in. Kaeso keeps one group by matching the identity provider's id for it.

- A value in the claim matches the group with that **identity provider id**, or else the group SCIM pushed under that name.
- When SCIM pushes a group that sign-ins already named, Kaeso takes that group over instead of making a second one. It matches by `externalId` first, then by `displayName`. Entra ID sends the group's object id as `externalId`, and Okta names groups the same way in its pushes and its claim.
- From then on, SCIM alone sets the group's members. The group takes SCIM's `externalId` and the name your provider gives it, so the claim still finds it after a rename at the provider.

Groups of one organization never match anything in another: every lookup is within the organization, and SCIM puts only the organization's members and the people it provisioned into a group.

## What a group gives

Open a group and set **What it gives**: an **Organization role** and a role in each of some projects. Choose **Save**; it applies at once to everyone in the group.

- A member holds what their own roles and all their groups give together. A group adds rights; it never takes away what a member's own role or another group gives.
- A group never makes anyone an owner. You give only roles whose rights you hold, and you change a group's members or what it gives only while you hold every right it gives.
- Your identity provider decides who is in SCIM groups and sign-in groups, so **Manage SSO**, which sets up SCIM and the provider, reaches every role your groups give. Give it only to people you'd trust with those roles.
- A project only a group gives shows the member with the role **From groups**. **Access** on the member's page names the group behind each right.
- Each project a group gives a role in can carry a list of **Models** from that project's catalogue. It limits only people the group alone makes members there: with several groups, their lists add up, a group without a list gives every model, and a role of the person's own, a sign-in rule that adds them to the project, or the organization's Owner or Admin role reaches every model. Their keys reach no further than the list. The member's own model list narrows it further. A model removed from the catalogue leaves the list.
- Removing someone from a project keeps what their groups give there; to take the project away, change their groups or what the groups give.

When someone leaves a group, the group is deleted, or what it gives changes, Kaeso applies it in the same moment. A project membership only groups gave ends, and the person's keys in that project are archived, as **Remove from project** does. That holds however the change arrives: a SCIM push, a sign-in whose claim no longer names the group, or a change in the console.

A custom role a group gives stays in use: changing its rights changes them for the group's members, and it can't be deleted while a group gives it.

The group rules under **Security** › **Single sign-on** › **Groups** keep working as before: they set roles at each sign-in. A group's own roles apply at once, also to groups from SCIM, so prefer them for new setups.

## Make a group

1. On the **Groups** tab, choose **Create group**.
2. Enter a name, up to 256 characters.
3. Under **Who sets its members**, choose **You, by hand**, or **Sign-ins** with the group's **Identity provider id** to set the group up before anyone in it signs in.
4. Choose **Create group**. The group opens; add members of the organization under **People**.

This needs the **Change member roles** right. Seeing groups needs **View members**.

## When people leave

- Someone removed from the organization leaves its groups made in Kaeso and from sign-ins. SCIM keeps them in its groups as the provider pushes them, marked **Not a member**.
- Deleting a group removes it with its members. A group from sign-ins comes back at the next sign-in whose claim names it. SCIM's groups are deleted only by the provider.

The audit log records `group.create`, `group.update`, `group.delete`, `group.member_add` and `group.member_remove`, with `via` set to `scim` or `sso` when the identity provider made the change.

## In the request log

Each request records the groups the person who sent it was in at the time; a change to someone's groups shows within a minute. Open a request to see them, filter the log by **Group**, or ask the usage timeline for `group_by=group`, where a request counts toward each of its groups. Exports carry a `groups` column. Requests from service accounts and those logged before have none.

## Limits

An organization keeps up to 5,000 groups. A sign-in is read for up to 1,000 values of its claim; values beyond 256 characters are left out. Once the organization has 5,000 groups, sign-ins make no new ones.

## Next steps

- [Single sign-on](single-sign-on.md): Connect your identity provider and name its group claim.
- [SCIM provisioning](../api/scim.md): Let your provider push members and groups.
- [Members and roles](members-and-roles.md): Give people roles in the organization and its projects.

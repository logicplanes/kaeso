---
title: Groups
description: Keep your identity provider's groups in Kaeso, from SCIM or sign-ins, or make groups of your own.
order: 23
---

Groups bring your identity provider's structure into Kaeso, so you don't rebuild teams by hand. A group arrives through SCIM, through the group claim of a sign-in, or you make it in the console. Each group is one object, however it arrives.

## Where groups come from

Open **Organization settings** › **Members** › **Groups**. The list shows each group's name, where it comes from, how many people are in it and when it last synced.

| Source | Members come from | Changed in Kaeso |
| --- | --- | --- |
| **From SCIM** | Your identity provider's pushes ([SCIM provisioning](../api/scim.md)) | Nothing; change it at the provider |
| **From sign-ins** | The group claim of each person's last sign-in through single sign-on | Name and identity provider id |
| **Made in Kaeso** | Members you add by hand | Name and members |

A sign-in reads groups once **Security** › **Single sign-on** › **Groups** names the claim that lists them ([single sign-on](single-sign-on.md#roles-and-projects-from-your-providers-groups)). Each value of the claim is a group: Microsoft Entra ID sends group object ids, Okta sends group names. A value no group has yet becomes a group named after it. Each sign-in then sets the person's groups from sign-ins to exactly what the claim lists; a sign-in without the claim changes nothing.

## How SCIM and sign-ins meet

The same group often arrives both ways: SCIM pushes it, and the person's token names it at sign-in. Kaeso keeps one group by matching the identity provider's id for it.

- A value in the claim matches the group with that **identity provider id**. For a group SCIM pushed without an `externalId`, it matches the group's name.
- When SCIM pushes a group that sign-ins already named, Kaeso takes that group over instead of making a second one. It matches by `externalId` first, then by `displayName`. Entra ID sends the group's object id as `externalId`, and Okta names groups the same way in its pushes and its claim.
- From then on, SCIM alone sets the group's members, and the group keeps the name your provider gives it.

Groups of one organization never match anything in another: every lookup is within the organization, and SCIM puts only the organization's members and the people it provisioned into a group.

## Make a group

1. On the **Groups** tab, choose **Create group**.
2. Enter a name, up to 256 characters.
3. Under **Who sets its members**, choose **You, by hand**, or **Sign-ins** with the group's **Identity provider id** to set the group up before anyone in it signs in.
4. Choose **Create group**. The group opens; add members of the organization under **People**.

This needs the **Change member roles** right. Seeing groups needs **View members**.

## When people leave

- Someone removed from the organization leaves its groups made in Kaeso and from sign-ins. SCIM keeps them in its groups as the provider pushes them, marked **Not a member**, and a group gives them nothing until they are members again.
- Deleting a group removes it with its members. A group from sign-ins comes back at the next sign-in whose claim names it. SCIM's groups are deleted only by the provider.

The audit log records `group.create`, `group.update`, `group.delete`, `group.member_add` and `group.member_remove`, with `via` set to `scim` or `sso` when the identity provider made the change.

## Limits

An organization keeps up to 5,000 groups. A sign-in is read for up to 1,000 values of its claim; values beyond 256 characters are left out. Once the organization has 5,000 groups, sign-ins make no new ones.

## Next steps

- [Single sign-on](single-sign-on.md): Connect your identity provider and name its group claim.
- [SCIM provisioning](../api/scim.md): Let your provider push members and groups.
- [Members and roles](members-and-roles.md): Give people roles in the organization and its projects.

---
title: Announcements from Kaeso
description: What Kaeso's maintainers show people in the console now and then, how the gateway checks it and how to turn it off.
order: 21
---

Now and then, Kaeso's maintainers have something to tell everyone who works with Kaeso: a new part of it, an event, a question. Such an announcement is a window with a picture, a short text and sometimes a button, and each person sees it once, when they open the console. It is on by default, and an instance admin [turns it off](#turn-it-off) with one switch.

It is for news alone. New releases stay under **Updates** and in **What's new in Kaeso**, and nothing about your install, your providers or your spend ever comes this way.

## When it shows

- **Once a person.** Whoever closed it or went on with **Next** has seen it, in every browser and app they sign in to. Until then it stays open: a press beside it doesn't close it, and neither does its button, which opens a page in a tab of its own. Whoever only closed the tab sees it again.
- **Only when they open Kaeso.** In a browser that is the first tab of the console, not one opened beside it; in the app for Windows or Linux it is when it starts, and in the app for Mac also when its closed window opens again. An announcement that arrives while someone works waits until they open Kaeso the next time, and so does one that comes after they have already clicked or typed.
- **After everything else.** When **What's new in Kaeso** or the question about the usage report shows, the announcement waits for the next time.
- **Until its last day.** Each one ends on a day its maintainers choose. After that nobody sees it, and the gateway deletes it.
- **Where it fits.** An announcement can be meant for a version of Kaeso and later. An older install doesn't show it until it is updated.
- **Not to newcomers.** Someone whose account is younger than an announcement never sees it.

It shows in the console's language: English, German or Chinese. It sends no email or notification, and leaves no mark in the console.

## How it reaches your install

After a [release check](upgrades.md#new-releases), the gateway asks the same server for the list of announcements, `update.kaeso.app/v1/announcements.json`. An unchanged list costs a short `304` answer. When there is a new one, the gateway fetches its pictures too, and keeps everything in PostgreSQL. The list and its pictures together get a minute; whatever isn't there by then waits for a later check, and a release check never fails because of it.

The browser never talks to `update.kaeso.app`. The gateway serves the text and the pictures itself.

The gateway believes nobody but Kaeso's maintainers, not even the server the list came from:

- **Two signatures.** Each announcement is signed with Ed25519 and with ML-DSA-87, which also holds against a [quantum computer](post-quantum.md). Both must fit one of the public keys built into the gateway. The service that hands the list out doesn't have the private keys, and no setting adds a key.
- **Every picture by its hash.** The signed text names each picture's SHA-256, size and format. A picture that differs is refused, and the announcement with it.
- **Text, not code.** An announcement holds paragraphs, lists, links to `https://` addresses and pictures. HTML and scripts are refused.
- **What was taken back stays back.** The maintainers can take an announcement back. An older list can't return it.

## What update.kaeso.app learns

Nothing about who saw what: the gateway sends no figure, not even how many people saw an announcement. The request carries only `User-Agent: kaeso-gateway`, as the release check does. Like every request, it is in the server's access log, with its address, for 14 days.

A button or a link in an announcement opens its page in a new tab, and that site then sees the visit, as with every link.

## What your install keeps

| What | For how long |
| --- | --- |
| Each announcement and its pictures | Until its last day |
| Who has seen it, without a time | Until its last day, or until the account is deleted |

The console and the API show nobody who has seen an announcement, not even instance admins. The gateway deletes what has ended within a day, whether it still looks for announcements or not.

## Turn it off

Any of these stops announcements for everyone. The gateway then fetches none, and once they are on again it reads the list anew before it shows any:

- **In the console:** an instance admin turns off **Announcements from Kaeso** under **Settings** › **Instance** › **Updates**. The instance audit log records the change.
- **In the configuration:** set `KAESO_ANNOUNCEMENTS=off` in `.env`, or `announcements = false` in the TOML file ([configuration](configuration.md#updates)), then restart the gateway. It overrides the console.
- **Without release checks:** with `KAESO_UPDATES_CHECK=false` the gateway talks to no release server, so there are no announcements either.

```bash
echo "KAESO_ANNOUNCEMENTS=off" >> .env
docker compose up -d --wait
```

When `KAESO_UPDATES_RELEASES_URL` points at your own mirror, the gateway asks that mirror for `/v1/announcements.json`, and a mirror without one announces nothing. With GitHub's API there, there are none. A demo install never shows any.

## Next steps

- [What Kaeso sends home](usage-report.md): See the daily usage report, which only goes out once an instance admin agrees.
- [Upgrades](upgrades.md#new-releases): See how the gateway looks for new releases.
- [Configuration](configuration.md#updates): Set announcements, feedback and the release check in `.env` or the TOML file.

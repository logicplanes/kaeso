---
title: Feedback from the console
description: What Send feedback sends, how the gateway signs it, what update.kaeso.app keeps and how to turn it off.
order: 20
---

Everyone signed in to the console can tell Kaeso's maintainers about a problem or an idea: **Send feedback** in the account menu, under your name, or on a phone at the end of **Settings**. The console hands the message to your gateway, and the gateway forwards it to `update.kaeso.app`. Nothing goes out until the person presses **Send feedback**, and the dialog shows them the exact text first.

## What a feedback holds

This is a whole feedback, as the gateway forwards it. **What's sent** in the dialog shows the person this text before they send it.

```json
{
  "schema": 1,
  "kind": "problem",
  "message": "The request log stays empty after I added a key.",
  "reply_to": "owner@example.com",
  "details": {
    "version": "{{version}}",
    "deploy": "compose",
    "browser": "Firefox 140",
    "system": "macOS",
    "page": "/orgs/$org/projects/$project/logs"
  }
}
```

| Field | Values | What it is |
| --- | --- | --- |
| `schema` | `1` | The format. |
| `kind` | `problem`, `idea`, `other` | What the person chose: **Problem**, **Idea** or **Something else**. |
| `message` | 1 to 2,000 characters | What they wrote. |
| `reply_to` | An email address, or `null` | Only when they tick **Kaeso may answer me by email**: the account's address, which they may change. |
| `details` | The five values below, or `null` | Only when they tick **Attach technical details**. |
| `details.version` | Such as `{{version}}` | The Kaeso version the gateway runs. |
| `details.deploy` | `compose`, `helm`, `kubernetes`, `cloud-run`, `ecs`, `fly`, `render`, `railway`, `azure-container-apps`, `other` | How Kaeso runs. |
| `details.browser` | Such as `Firefox 140`, or `null` | The browser and its major version. |
| `details.system` | `iPadOS`, `iOS`, `Android`, `ChromeOS`, `Windows`, `macOS`, `Linux`, or `null` | The operating system. |
| `details.page` | Such as `/orgs/$org/projects/$project/logs` | The console page as its route: `$org` and `$project` stand where the ids were, and the query is left out. |

The gateway checks every field before it sends anything: `version` and `deploy` must be its own, and `page` must be a route without ids.

## What it never holds

- Logs, keys, prompts, answers or any other request content
- Names or ids of organizations, projects, users or keys, and the account's name
- Your domain, public URL, host names or IP addresses
- Anything from the usage report, or anything that links a feedback to it

What a person writes in the message is theirs to choose; the dialog asks for what happened, not for data.

## How it travels

The browser never talks to `update.kaeso.app`. It posts the feedback to the gateway's Platform API, and the gateway sends it on, so every feedback comes from a gateway.

```mermaid
sequenceDiagram
    accTitle: How a feedback travels
    accDescr: The console posts the feedback to the gateway. The gateway registers its key once, gets a challenge, solves it and sends the signed feedback to update.kaeso.app, which answers with a reference.
    participant C as Console
    participant G as Gateway
    participant U as update.kaeso.app
    C->>G: POST /platform/v1/me/feedback
    G->>U: Register the install's key (first time only)
    G->>U: Ask for a challenge
    U-->>G: Challenge
    G->>G: Proof of work, about a second
    G->>U: Signed feedback with the proof
    U-->>G: Reference
    G-->>C: Sent
```

- **The install's key.** At its first feedback, the gateway makes an Ed25519 key pair. The private key is kept in the database, encrypted with the [master key](configuration.md#master-keys) like provider keys; `update.kaeso.app` keeps only the public key. The key is all it knows the install by: the gateway registers it alone, and nothing else refers to it.
- **The signature.** Every request carries an HTTP message signature ([RFC 9421](https://www.rfc-editor.org/rfc/rfc9421)) over the method, the path and the body's digest ([RFC 9530](https://www.rfc-editor.org/rfc/rfc9530)), with the time and a random nonce. `update.kaeso.app` refuses a wrong signature, a time more than five minutes off and a nonce it saw before.
- **The proof of work.** Before each feedback, `update.kaeso.app` hands out a challenge that costs the gateway about a second of one core and 8 MiB of memory (Argon2id), bound to that exact body. The gateway computes it outside the threads that answer requests, one at a time.

Kaeso is open source, so nobody can prove a request comes from an unchanged gateway. These measures make abuse slow and traceable instead: a key can be blocked, each key may send only a few messages a day, new keys are limited per day, and each message costs a second of work. They don't stop a person from writing nonsense, and someone willing to run many installs for days can still send more than they should; the maintainers then turn the channel off for a while.

## Limits

- On the gateway: 5 feedbacks a person an hour, 30 an install a day. A refusal says how long to wait.
- On `update.kaeso.app`: 10 a day for a key registered at least a day ago, 2 a day for a newer one; a limit for all installs together; and a few new keys an address a day, counted in memory only.

## Turn it off

Any of these hides **Send feedback** for everyone:

- **In the console:** an instance admin turns off **Feedback from the console** under **Settings** › **Instance** › **Updates**. The instance audit log records the change.
- **In the configuration:** set `KAESO_FEEDBACK=off` in `.env`, or `feedback = false` in the TOML file ([configuration](configuration.md#updates)), then restart the gateway. It overrides the console.
- **Without release checks:** with `KAESO_UPDATES_CHECK=false` the gateway talks to no release server, so feedback is off too.
- **With a mirror:** when `KAESO_UPDATES_RELEASES_URL` points at your own mirror, feedback goes to that mirror's `/v1/feedback` instead. With GitHub's API there, it is off.

```bash
echo "KAESO_FEEDBACK=off" >> .env
docker compose up -d --wait
```

Turning off the [usage report](usage-report.md) leaves feedback on: a person sends each feedback on purpose. When the gateway couldn't reach the release server at its last check, the dialog still opens and says why it can't send. A demo install never offers it.

## What your install records

The instance audit log records **Feedback sent to Kaeso's maintainers** with who sent it, its kind, and whether a reply address and details were attached; never the message. **Settings** › **Instance** › **Updates** shows, with **See how it's sent** beside **Feedback from the console**, the key's fingerprint and when feedback last went out.

## What update.kaeso.app keeps

| What | For how long |
| --- | --- |
| Each feedback: its fields above, when it arrived, the key's fingerprint, and whether the key was new | 180 days after it arrived |
| Each key: the public key, when it was registered and last used | 365 days after its last use |
| Addresses, for the per-address limits | In memory only, never stored |

The maintainers read feedback privately and use a reply address only to answer that feedback. Nothing is shared, published or combined with the usage report. Like every request, it is in the server's access log, with its address, for 14 days. Kaeso's [privacy policy](https://kaeso.app/privacy#feedback) is the binding description.

## Next steps

- [What Kaeso sends home](usage-report.md): See the daily usage report, which is separate from feedback.
- [Instance administration](../console/instance-administration.md#update-kaeso): Turn feedback off in the console.
- [Configuration](configuration.md#updates): Set feedback, the report and the release check in `.env` or the TOML file.

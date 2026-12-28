---
title: Keep, export and delete logs
description: Choose what request logs keep and for how long, keep media, export logs and delete them for good.
nav: Keep and export logs
order: 8
---

Choose what a project's request logs keep and for how long, keep the media inside requests, export logs for spreadsheets or datasets, and delete them for good.

## Retention

Each organization chooses what it keeps, and for how long, under **Settings** › your organization › **Logging**:

| Setting | Default | What it does |
| --- | --- | --- |
| Log request content | On | Whether request and reply bodies are kept with their log entries |
| Keep media | Off | Whether logged content keeps its images, audio and files, up to 10 MiB a request |
| Metadata retention | 90 days | How long log entries are kept |
| Content retention | 30 days | How long request and reply bodies are kept. Never longer than the metadata |

Shortening a retention deletes older entries at once, after you confirm it, and the entries it keeps then expire by the shorter retention too; lengthening it applies to new ones. The install sets the defaults for new organizations and the longest retention an organization may choose ([instance settings](instance-administration.md#change-install-settings)). Changing these settings, or content logging or kept media for the organization, needs the right **Manage log settings** and a recent sign-in.

A project can turn content logging off for itself in its **Settings**, with the right **Switch content logging**. An app keeps a single request's content out with the header `kaeso-log-content: off` ([model API](../api/model-api.md#keeping-content-out-of-the-log)). It can't turn it on while the organization has it off. The same right switches **Keep media** for the project, which can't be on while the organization keeps none.

## Media in requests and replies

By default, request logs keep no media. An image, an audio clip, a video or a file inside a request or a reply is logged as its media type, its size and, for an image, its dimensions. The tabs name it with what is known, such as **Image** and **PNG, 1,024 × 768, 1.2 MB, not kept**. Media in a tool call's arguments or answer is logged the same way. Inside longer text, such as Markdown or a tool's answer, a `data:` URL gives way to a note like `[kaeso_media: image/png, 1258291 bytes, not_kept]`. A request body that isn't JSON, or is nested more than 128 levels deep, is logged as one file. Base64 counts as a file even when it is wrapped into lines or not quite valid.

Turn on **Keep media** to keep these files with the content: under **Settings** › your organization › **Logging** for the organization, and in a project's **Settings** for the project. Both must be on, and content logging too. Kaeso then keeps what apps send inline or upload, and the images and speech that models return.

A request keeps at most 10 MiB of media, counted in the order the files appear across the request and its reply. A file that no longer fits shows as **too large to keep**. A streamed image or speech reply is logged the same way as one that arrives whole. Kaeso never keeps the video a video model makes, which the app fetches in a later request, or the audio of a realtime session.

The **Request** and **Reply** tabs show a kept image small and, once pressed, in a window as large as it fits, play kept audio and video, and offer every file as a download. The console draws or plays only a file whose bytes are a PNG, JPEG, GIF, WebP or AVIF image, or MP3, WAV, Ogg, FLAC, MP4 or WebM audio or video. Anything else, such as an SVG, an HTML page or a PDF, is a download only. Media on the web is shown as a link, and the console never fetches it.

With content logging on, Kaeso logs a transcript's text and the reply of an image or speech request, with its media kept or left out as above.

Content logged before Kaeso left media out keeps the media it was stored with until its content retention ends. To remove it sooner, shorten the **Content** retention or [delete the logs](#delete-logs) of those days.

Kept media counts toward the space under **Storage**, is deleted with the content when its retention ends, and is part of an export with content.

## Export logs

**Export** downloads the requests that match the current filters:

| Format | Holds |
| --- | --- |
| CSV | Metadata, for spreadsheets. The cost is in `cost_usd`, and in an organization with another currency also in that currency, such as `cost_eur` ([currencies](../concepts/currencies.md)) |
| JSON Lines | Metadata, one request per line |
| JSON Lines with content | Metadata, and the stored requests and replies |

Exporting needs the right **Export logs**, and with content also **View prompts and outputs**.

**Add to dataset** copies the requests that match the filters, up to the newest 1,000, into a [dataset](datasets.md) for evals; the same button in a request's inspector copies that request. It needs the right **Add logged requests to datasets**.

On **Tools**, **Export** downloads the tool calls that match the filters there, in the same three formats; with content, each call carries its stored arguments and result. The file is named `kaeso-tool-calls-…`.

In CSV, Kaeso puts every text value in double quotes. It adds a `'` in front of a value that starts with `=`, `+`, `-`, `@`, a tab or a carriage return. It does the same for a value that holds `;`, `|` or a tab, and after such a separator when one of those characters follows. A spreadsheet then shows the value as text instead of running it as a formula, whichever separator it splits on.

## Delete logs

The **Storage** tab, under **Logging**, shows how many entries the organization keeps and the space they take, per project. **Logical size** counts every request's content as it was received; **On disk** counts a long message that a conversation repeats in later requests once, which is how Kaeso stores it, and every request still reads back exactly as it was sent. It and the **Deletions** tab need the right **View log storage**.

1. On the **Deletions** tab, choose **Delete** beside **Delete logs**.
2. Choose whole UTC days, and every project or one.
3. Type `delete` to confirm.

Kaeso deletes the logs of those days for good, and keeps the usage and costs. The list shows each deletion as **Queued** or **Done**, and at most 10 deletions wait at a time. It also lists the deletions a shorter retention starts, as **Shorter metadata retention** or **Shorter content retention**. A deletion that failed and waits to run again shows "Retrying:" and the error. Deleting needs the right **Delete logs** and a recent sign-in.

## Personal data in logs

Request logs often hold personal data. Every entry keeps the client IP address, the user agent and the key or member that sent the request. With **Log request content** on, as it is at first, an entry also keeps the request and the reply: whatever people typed and the app sent, such as names, email addresses or customer records.

The logs stay in your install's own databases, and Kaeso sends none of them to its maintainers ([what Kaeso sends home](../self-hosting/usage-report.md)). Whoever runs the install and the organizations on it decide what is kept, and data protection law such as the GDPR applies to these logs as to any other personal data they keep.

To keep less, or to answer a person who asks about their data:

- Turn off **Log request content** for the organization or a project, or send `kaeso-log-content: off` with a request ([retention](#retention)).
- Shorten **Content retention** and **Metadata retention**, which start at 30 and 90 days.
- Keep email addresses, phone numbers, IBANs, card numbers and IP addresses out of stored content with built-in rules and **Mask in the request log** ([built-in rules](guardrails.md#built-in-rules)).
- Find a person's requests on the **Request logs** page by their member or key, then [export](#export-logs) them, or [delete](#delete-logs) the days that hold them.

## Next steps

- [Request logs](request-logs.md): Find a request, watch the running ones and follow a coding session.
- [Datasets](datasets.md): Collect logged requests as test cases for evals.
- [Requirements](../self-hosting/requirements.md): Plan the disk space request logs take.

---
title: Datasets
description: Collect test requests with what a good reply holds, by hand, from a JSON Lines file or from the request log.
order: 12
---

The **Datasets** tab of a project's **Evals** page keeps sets of test requests. Each item is a request and, optionally, what a good reply holds, so an eval can run the same requests against models and prompt versions and score their replies.

You need the right **View datasets** to see the tab (without **View evals**, the **Evals** page shows only the datasets) and **Manage datasets** to change datasets. Copying logged requests also takes **Add logged requests to datasets**, which needs **View prompts and outputs**. Datasets hold prompts and replies, so all three are sensitive; the Developer and Admin roles have them, the Viewer role doesn't.

## Add a dataset

Open the project's **Evals** page, switch to **Datasets**, choose **Create dataset**, give it a name and, optionally, a description. Open it to add items in one of three ways.

- **Add item** takes a message, an optional system message, the **Expected reply** and **Prompt variables**.
- **Upload** takes a JSON Lines file, one item per line. A file with one bad line adds nothing and names the line.
- **Add to dataset** on the **Request logs** page copies the requests its filters keep, up to the newest 1,000. The same button in a request's inspector copies that request; it is greyed out for a request whose content wasn't logged.

A request copied from the log keeps what the app sent, in Chat Completions form, and its reply's text becomes the expected reply. A request that filled in a [library prompt](prompts.md) keeps the values of its variables, so an eval can fill the prompt in again. Requests without logged content, requests that generate no text such as embeddings, and items over 256 KiB are left out, and the message says how many.

## Item format

Each line of an upload, and of an export, is one item:

```json
{"input": {"messages": [{"role": "user", "content": "Where is my parcel?"}]}, "expected": "It arrives tomorrow.", "variables": {"company": "Acme"}, "metadata": {"ticket": 4471}}
```

| Field | Holds |
| --- | --- |
| `input` | An OpenAI Chat Completions request body without `model`, since each eval candidate names its own. Tools, images and settings such as `temperature` stay; `stream` is left out. |
| `expected` | What a good reply holds: text, or any JSON for replies with structure. Optional. |
| `variables` | Values for the variables of a library prompt an eval fills in, as strings. Optional. |
| `metadata` | Anything else to keep with the item, up to 32 keys. Optional. |

Kaeso checks each `input` as a model request would be checked and stores it in one form, so items read the same however they were added.

## Change, export and archive

Open an item to change what it expects and its variables, or to remove it. **Export** saves every item as JSON Lines in the upload's format. **Archive dataset** keeps its items for the evals that ran on them but stops every change; archived datasets are listed under **Archived**.

A project holds up to 100 datasets, a dataset up to 10,000 items, and an upload up to 32 MiB. The audit log records every change and every export.

## Next steps

- [Prompts](prompts.md): Keep the prompts an eval compares in versions.
- [Request logs](request-logs.md): Find the requests worth keeping as test cases.
- [Members and roles](members-and-roles.md): Give people the rights to view and manage datasets.

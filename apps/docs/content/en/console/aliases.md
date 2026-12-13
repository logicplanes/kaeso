---
title: Aliases and model names
description: Name models your own way with aliases and model lines, and see how Kaeso finds the model a request names.
order: 3
---

Give a project's models names of your own. An alias such as `fast` sends each request to the right model, with fallbacks, and a model line such as `claude-opus-latest` follows a family's newest model. Managing them needs the right **Manage models**.

## Create an alias

An alias is the project's own name for a model, such as `fast`. Apps send it as the model, and its route picks the model that answers, so you change models without touching the apps.

On the **Aliases** tab, choose **Create alias**. The route editor fills the page: name the alias, then pick a shape under **Start from** (one model, a fallback chain, a route by a header, long prompts to another model, an A/B test, the cheapest model, the fastest model, or requests sorted **By difficulty** or **By task**), or choose the first step's model and add fallbacks, conditions, splits, best steps and classify steps with **+** ([alias routes](../concepts/alias-routes.md)). A name has 1 to 200 characters, without spaces or `/`, and may not differ from another alias's only in case, `_` or `-` ([names as apps show them](#names-as-apps-show-them)). An alias wins over a model with the same name, and the list marks it **Shadows a model**.

![The route editor for the alias sturdy: a start step, then Claude Sonnet 5.5 with two fallback models under it on dashed lines](images/alias-route.webp "The route editor: this alias tries one model, then falls back to two others in order.")

To start from an existing alias, choose **Duplicate** in its row's menu or in the route editor's header. The editor opens with its route, unsaved, under the first free name such as `fast-copy`; saving creates a second alias and leaves the first as it was.

Conditions and splits branch downward, their branches side by side; a model's fallbacks hang under it on a dashed line, in the order they are tried, so the route stays as narrow as its widest row of steps. A step's menu, from its **⋯** or with Shift F10, puts a step before it, moves a model to be tried earlier or later, swaps a condition's **Then** and **Else**, or removes it. ⌘Z undoes, ⌘⇧Z redoes and ⌘S saves. A model step's panel sets its timeout and **Try again**: how many times it tries its model again after a short-lived failure, or **The project's setting**. A best step's panel sets what it compares its branches by and shows each branch's current number, read anew every 15 seconds.

A classify step asks a decision model which of its labels fits each request, and the request takes that label's branch, or **Else** when none fits surely enough ([classify](../concepts/alias-routes.md#classify)). **+** offers it only where it stands before every model. Its panel chooses the **Decision model** from the project's models that answer choice questions; with none, it says to add a decision model on the **Models** tab. Each label has a **Name**, such as `simple`, and **Requests that fit it**, the sentence the model reads to tell requests apart; a **Least probability** makes a label stricter. **Add label** adds up to 8. **Reads** chooses the user's last message, first message or every message, and **Also read the system prompt** adds it. **Question and limits** holds the question the model is asked, how long a request waits for the label and how much text the model reads. On the canvas, each label's branch is named after it, and **Else** hangs under the step on a dashed line.

Requests take the route once you choose **Save**. Before that, **Changes** shows what saving would change, the saved alias against the draft, line by line. **Audit log** is the [audit log](organizations-and-projects.md#read-the-audit-log) of this alias alone: who created, changed or deleted it, and when, filtered by actor and days. Choose an entry to see the alias before and after; **Restore this version** puts that route back in the editor, and it takes effect once you save it. **See its requests** opens the [request log](request-logs.md) filtered to this alias, for someone who may read it.

### Test a route

**Test** has two modes. **Real request** sends a message through the route as you, saved or not, with the headers you add. The canvas colors each step the request tried by its answer: green for a 2xx status, amber for a 4xx and red for a 5xx, with the status and, for a step that failed, its time. The panel lists the steps it took, then the reply. The request counts against your limits, is charged to the project and appears in the [request log](request-logs.md) with the source **Playground**; **Open in request log** shows it. **Preview** describes a request instead (its API format, input tokens, what it uses, its API key and its headers) and lights up the steps it would take, each model with its try; nothing is sent. **Draw again** draws anew the splits a request draws for itself. Preview asks no decision model: choose the label each classify step gives, or **Else**, and the canvas lights up that branch. A real request shows each label the decision model gave, how sure it was and how long it took, or why the request took **Else**.

A split by caller keeps every caller on one branch, so all your real requests take the same branch whatever its weight; choose an API key in **Preview** to see where that key's requests go. A split by header does the same for each value of its header, and draws anew for a request without it.

## How a request names a model

Kaeso looks up the model a request names in this order:

1. An alias of the project: `fast`.
2. A provider and a model: `anthropic/claude-haiku-4-5`.
3. A model id: `claude-haiku-4-5`.
4. An alias's name as an app shows it: `Opus 5.5` for the alias `opus-5.5`.

If two providers have a model with the same id, use the `provider/model` form. Kaeso splits it at the first `/`, so a model id that contains `/` keeps it: `togetherai/Qwen/Qwen3.5-9B` names Together AI's `Qwen/Qwen3.5-9B`.

A model id can contain `/`, such as OpenRouter's `anthropic/claude-sonnet-4.5` or Groq's `openai/gpt-oss-20b`. Kaeso looks for a provider and a model before a model id, so a name that starts with another provider's id goes to that provider. In a project with OpenRouter's `openai/gpt-4o` and OpenAI's `gpt-4o`, `openai/gpt-4o` calls OpenAI. Put the provider in front to be sure: `openrouter/openai/gpt-4o` always calls OpenRouter's model, and `groq/openai/gpt-oss-20b` always calls Groq's.

### Names as apps show them

Some apps send a model's display name instead of its id. In Grok Build (formerly Cursor), for example, a custom model named `Opus 5.5` with Kaeso as its OpenAI base URL sends `"model": "Opus 5.5"`. When no alias, `provider/model` or model id has a name exactly, Kaeso spells the name out and looks among the aliases again. It trims the name, lowercases it, and reads each run of spaces, `_` and `-` as one `-`, so `Opus 5.5`, `opus 5.5` and `OPUS_5.5` all reach the alias `opus-5.5`.

Only aliases are found this way; a model id needs its exact name. The [request log](request-logs.md) shows the name the app sent as the requested model and `opus-5.5` as the alias, and `/v1/models` lists the alias as `opus-5.5`.

Two aliases whose names differ only in case, `_` or `-` would share a spelling, so Kaeso refuses a new or renamed alias whose spelling another alias has. Pairs saved before that keep working by their exact names, and the list marks them **Name clash**. A request that spells their shared name gets 404 with both names; rename one of them, and its old name then reaches the other.

## Model lines

A model line is a name such as `claude-opus-latest` that [KPMR](../kpmr/index.md) keeps pointed at a provider's newest stable model of a family. Add one, and apps that call it get the newest model without anyone changing an alias.

In **Add models**, choose **Add a … model line** under the search results: the list shows each line of the provider with the model it points at now. Choose how the project follows it, then **Add line**. The line appears in the catalogue as `anthropic/claude-opus-latest`, marked **Line** with its model, and apps, aliases, model access and limits use it like any model; a limit that names it counts every model it reaches. Its values are those of the model it points at.

| Policy | When KPMR moves the line |
| --- | --- |
| Follow automatically | The line moves within the hour. The default |
| Ask first | The line waits, and members with `models.manage` get a notice. **Move** moves it, **Keep** stays and asks again only for a newer model |
| Delay | The line moves 1 to 30 days after KPMR moved, so a launch-day release has time to settle. **Move** moves it sooner |
| Pin | The line stays until you choose another policy |

A line never moves to a model it can't call: when the project has no provider key for the provider, or when a key, member or service account that may call the line may not call the new model, it stays and its sheet says why. **Move back** returns the line to the model it pointed at before and pins it. Each move is in the [audit log](organizations-and-projects.md#read-the-audit-log), and the **Model line moves** notice and the `line.moved` and `line.move_available` [webhook events](webhooks.md) report it. The [request log](request-logs.md) shows the model that answered and the line the app named.

## Next steps

- [Alias routes](../concepts/alias-routes.md): See how a route falls back, branches and splits requests.
- [Models and aliases](models-and-aliases.md): Add the models an alias can route to, and change their values.
- [Request logs](request-logs.md): Find the requests an alias served and the steps it tried.

---
title: Evals
description: Send a dataset to models and prompt versions, score their replies, and compare them before you change what apps get.
order: 13
---

An eval sends each item of a [dataset](datasets.md) to each candidate, a model with an optional [prompt](prompts.md) version, and scores the replies. Its results show, per candidate, how many replies passed each scorer, the mean score, the cost and the time, and per item every candidate's reply side by side.

You need the right **View evals** to see the evals on the **Evals** page and **Run evals** to start or cancel one. Both are sensitive, as results hold prompts and replies, and need **View datasets**; the Developer and Admin roles have them.

## Start an eval

1. Open the project's **Evals** page and choose **Create eval**, or choose **Run an eval** on a dataset.
2. Give it a name and choose the dataset.
3. Add up to 8 candidates. Each names a model of the project's catalogue and, optionally, a prompt of the library and its version; without a version it takes the one labelled `production`, and the eval keeps that number.
4. Add up to 16 scorers, and choose how many calls run at once, from 1 to 16.
5. Check the estimate and choose **Start eval**. An eval of 1,000 calls or more asks once more before it starts.

An eval calls the models as you, the way the Playground does: your model access, the project's and your limits and budgets, and the guardrails apply. An eval started with an API key needs a key with inference access and also keeps that key's model access, limits and budgets; it ends once the key is disabled, archived or expires. Each call is logged with the source **Eval** and is charged to the project. A project runs 2 evals at a time; the others wait as **Queued**. While an eval runs, its dataset's items can't change.

## Scorers

Each scorer gives a reply a score from 0 to 1, and the reply passes when the score reaches the scorer's threshold: 1 by default, 0.5 for a judge.

| Scorer | Scores 1 when |
| --- | --- |
| Exact match | The reply is the item's expected reply, trimmed, or the same JSON when the item expects JSON. |
| Contains | The reply holds the expected reply, or the text you give it. Case counts. |
| Regular expression | The pattern matches somewhere in the reply. |
| Valid JSON | The reply is JSON, also inside one Markdown code block. |
| JSON Schema | The reply is JSON that the schema accepts. References to other documents aren't followed. |
| Model as judge | A model you choose reads your rubric, the request, the expected reply and the reply, and gives a score from 0 to 1 with a reason. |

An item without an expected reply isn't scored by exact match or by contains without text. The judge's calls are logged and charged like the candidates' calls.

## Estimate and limits

The estimate adds up each item's input tokens, counted roughly from its size, and its most output tokens at each model's prices, and a judge's calls. **At least** means a model has no price or no output limit, so the eval may cost more. **Free** means every model's price is zero; the calls still count against your limits.

When a rate limit refuses a call, the eval waits until it resets and goes on. When a provider fails or doesn't answer in time, the eval tries that item up to 3 times. When a budget is used up, the eval stops as **Budget used up** and keeps its results.

## Cancel an eval

**Cancel eval** ends the eval at once as **Cancelled**. Its calls in flight stop within seconds, on whichever gateway sends them, and no more start. Calls that were answered keep their replies, their cost and their place in the request log; a stopped call shows in the request log with status 499. Items the eval didn't finish show as **Skipped**.

When a gateway restarts during an eval, another gateway takes over its items right away; when a gateway stops without warning, another takes them over within a minute.

## Read the results

Open an eval to see its state, its progress and how each candidate did. The progress counts the calls that ended, and the ones running now or skipped. An item whose call runs links to its request, which the request log shows among the running requests. **Items** lists every item with each candidate's passed scorers; open one to read the request, the expected reply, each candidate's reply with its scores and reasons, the feedback scores its request got, and a link to that request in the request log. **Export** saves the results as CSV, one row per item and candidate.

## Next steps

- [Datasets](datasets.md): Collect the items an eval sends.
- [Prompts](prompts.md): Move `production` to the version that scored best.
- [Request logs](request-logs.md): Filter by the source **Eval** to see every call of the evals.

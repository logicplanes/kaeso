---
title: Currencies
description: How an organization shows spend, prices and budgets in its own currency while Kaeso counts in US dollars.
order: 5
---

Each organization has a currency, US dollars unless an owner or admin sets another. The console shows every amount of the organization in it: spend, model prices and spend budgets. Underneath, Kaeso stores and calculates every price and every cost in US dollars, so limits, logs and the Platform API stay exact and add up, and it converts at the European Central Bank's daily rates where people read and enter money.

```mermaid
flowchart LR
  accTitle: Where the organization's currency comes in
  accDescr: The gateway fetches the reference rates the ECB publishes once a working day. Requests are costed and stored in US dollars, and the organization reads spend, prices and budgets in its own currency.
  ecb[ECB reference rates]:::outside --> gateway[Gateway]:::accent
  gateway --> stored[Spend stored in USD]
  stored --> shown[Spend, prices and budgets in the organization's currency]
```

## Choose the organization's currency

Under **Settings** › your organization › **General**, **Currency** lists US dollars and every currency the install has a rate for, each with its name. Changing it needs **Edit organization** and is written to the audit log; every member sees the new currency at once. An install without rates offers US dollars only and says why.

## Where the rates come from

The rates are the European Central Bank's [euro foreign exchange reference rates](https://www.ecb.europa.eu/stats/policy_and_exchange_rates/euro_reference_exchange_rates/html/index.en.html), about 30 currencies against the euro. The ECB publishes them around 16:00 CET on every working day.

- **Daily fetch.** The gateway fetches them in the background and checks again every six hours; a failed fetch is tried again after 15 minutes. Requests never wait for it.
- **First fetch.** An install without rates fetches the last 90 days, so recent spend converts at the rates of its own days.
- **US dollar rates.** A rate per US dollar is a cross rate of the same day: the ECB's rate of the currency divided by its rate of the US dollar, kept to 12 decimal places.
- **Kept rates.** When a fetch fails, Kaeso keeps the rates it has and the console shows their date. A currency the ECB stops listing keeps its last rate.

Instance admins turn the fetch off under **Fetch exchange rates** in [instance administration](../console/instance-administration.md#change-install-settings); the rates already fetched stay. Operators point it at a mirror with `exchange_rates.url` ([configuration](../self-hosting/configuration.md#exchange-rates)).

## Spend

Analytics, the overviews, the breakdowns, the request logs, the Playground, shared links and the weekly and monthly cost emails show spend in the organization's currency, such as `€12.40`.

- **Each day's rate.** Spend converts at the rate of the day it was spent, a weekend or holiday at the working day before; a total adds up each day's amount. Days before the oldest rates use the latest, and the list in Analytics says which rates it used.
- **Your locale's format.** The symbol, its position and the separators follow your language, such as `€12.40` in English and `12,40 €` in German.
- **Downloads.** A breakdown's CSV and the request log's CSV export have the cost in the organization's currency, named by its code, and the cost in US dollars beside it for accounting.

The instance's own pages, which span organizations, stay in US dollars.

## Prices

Prices KPMR supplies are in US dollars; the console shows them in the organization's currency at the latest rate.

Where you set prices by hand, in a project's [own prices](#project-prices) and in custom models, the editor starts in the organization's currency, and **Currency** takes any other currency with a rate. Prices are kept as entered and costed in US dollars at the latest rate, so €2.50 per million tokens costs $2.7535 at 1.1014 dollars to the euro; converted prices keep nine decimal places. A currency needs a rate when you enter it, and should its rate later be missing, requests at those prices show an unknown cost instead of a wrong one.

## Project prices

A project can pay prices of its own instead of KPMR's: a negotiated discount or a committed-use contract with a provider, an internal chargeback rate, the cost per token of a model you host yourself, or a reseller's margin. They are under **Models** › **Prices** ([prices](../console/models-and-aliases.md#prices)), on the Platform API at `…/projects/{project}/prices`, and in `kaeso price` ([CLI reference](../cli/reference.md#kaeso-price)).

- **Per model.** Any price KPMR knows for the model: input, output, cache reads and writes, reasoning, audio and image tokens, long prompts, and prices per image, second, character, video, search or rerank query. A price the project leaves out is KPMR's, unless the project's own token prices turn KPMR's off, as below.
- **As a percentage** of KPMR's price, for one model or for every model of a provider, such as 80 for a 20 % discount. A model's own prices come first, then its percentage, then its provider's.
- **From a start time**: now, or a day up to five years ahead, such as the first day of a contract. A scheduled price can be cancelled until it starts.
- **With a note**, such as "Contract 2027".

The order is **project price › KPMR's catalogue**. A price the project sets without long-prompt, image, audio, reasoning or unit prices turns KPMR's off, so a negotiated price holds for every prompt. Only KPMR's price per web search stays, because providers bill searches on top of the tokens; the project's own price per web search in turn leaves KPMR's other prices on. OpenRouter's reported cost and the costs providers report for video jobs are KPMR's price for those requests: a percentage applies to them, and a project's own token prices don't replace them.

Everything that costs a request uses the project's price: the `kaeso-cost` header and `usage.cost`, the request log and its exports, analytics, spend budgets with what running requests hold ([how limits work](limits.md)), budget alerts, the `best: cheapest` route step, the Playground, evals, and batches at the provider's batch share of it. A model KPMR can't price is priced once the project prices it, so a spend budget admits it.

Some replies say that the provider bills them at another rate than its price list. Kaeso then multiplies the price the project pays, except for web searches:

| The reply says | Kaeso costs it at |
| --- | --- |
| Anthropic's `speed: "fast"` ([fast mode](https://platform.claude.com/docs/en/about-claude/pricing#fast-mode-pricing)) | 2 times the price |
| Anthropic's `inference_geo: "us"` ([data residency](https://platform.claude.com/docs/en/about-claude/pricing#data-residency-pricing)) | 1.1 times the price |
| OpenAI's `service_tier: "flex"` ([flex processing](https://developers.openai.com/api/docs/guides/flex-processing)) | Half the price |
| Google AI Studio's `serviceTier: "flex"` ([flex inference](https://ai.google.dev/gemini-api/docs/flex-inference)) | Half the price |
| Google AI Studio's `serviceTier: "priority"` ([priority inference](https://ai.google.dev/gemini-api/docs/priority-inference)) | 1.8 times the price |
| Any other OpenAI `service_tier` with prices of its own, such as `fast` or `priority`, or Anthropic's advisor tool, which another model answers | The list price, marked **Unknown**: the provider bills more, and KPMR lists no price for it |

A compaction by Claude counts as a call of its own, at the price for its own prompt's length.

History stays as it was. A request costs the price in force when Kaeso admitted it, also when the price changes while it runs, and nothing already logged is costed again. The request log keeps, for each request, where its price came from (`kpmr`, `project`, `provider` or `source`), the project's price version and the token prices it was costed at. KPMR's price changes never change a project's price; **Prices** shows when KPMR's price moved since the project's was set.

Setting, scheduling and removing prices needs **Manage prices** (`prices.manage`), which project admins hold; give it to billing people in a custom role ([rights](rights.md)). Every change goes into the audit log with the old and the new price. A project's prices are its own: no other project or organization reads them.

## Spend budgets

A spend budget is set and shown in the organization's currency and kept in it. Kaeso checks it in US dollars at the latest rate, so a budget of €40 refuses requests once the month's spend reaches what €40 buys that day. Changing the organization's currency converts every spend budget of its projects at the latest rate, to the cent, and writes each to the audit log. Budget alerts and their emails name the budget in its currency.

## On the Platform API

`GET /platform/v1/orgs/{org}` returns `currency`, and `PATCH` sets it. The usage and timeline endpoints, the request log and shared links give each `cost` in US dollars and `converted_cost` in the organization's `currency`. A spend budget's `amount` and `used` are in its `currency`, and the request log's `min_cost` filter takes an amount in the organization's currency. `GET /platform/v1/me/exchange-rates` lists the rates ([Platform API](../api/platform-api.md)). The request log keeps a cost to 12 decimal places of a dollar and usage to 9, and a budget rounds each request up to the ninth, so their sums can differ by a billionth of a dollar a request.

## Next steps

- [Organizations and projects](../console/organizations-and-projects.md#change-organization-settings): Set the organization's currency.
- [Models and aliases](../console/models-and-aliases.md): Override a model's prices.
- [Limits and budgets](../console/limits-and-budgets.md): Set spend budgets in the organization's currency.

---
title: Models and aliases
description: Choose the models a project may call, adjust their values, and give them names of your own.
order: 2
---

Choose the models a project's keys may call, and give them names of your own. The project's catalogue, on its **Models** page, lists those models, and Kaeso refuses a request for any other. Changing models, their values and aliases needs the right **Manage models**.

![The Models page of a project, listing each model with its provider, context window and prices](images/models.webp "Models: the project's catalogue, with each model's prices.")

## Add models

Choose **Add models**, then pick a provider from the searchable list next to the search field and search its models. Providers your organization has connected come first. The dialog remembers the provider until you reload the console or sign out. Before you pick one, it starts on the first provider the organization has a key for. If the organization has no [provider key](provider-keys.md) for it, the dialog says that requests to its models fail until someone adds one.

The dialog lists models newest first, each with its context window and its input and output prices. A router, a model that picks another model for each request, such as Standard Compute's `standardcompute`, comes first and is marked **Router**. When more than 50 models match, it shows the first 50 and says how many match, so search to narrow them down. Select one or more and add them. **Include deprecated** lists deprecated models too, and **Review values** shows a model's values before you add it.

Each model brings its prices, limits and capabilities from [KPMR](../kpmr/index.md), the Kaeso Provider & Model Registry. Two shortcuts cover the rest:

- **Add every current OpenAI model**, and the same button for each other provider, adds each of the provider's text and embedding models that isn't deprecated. It skips models already in the catalogue, and doesn't add models that appear later. The dialog says how many models it adds, and warns before you add 50 or more.
- **Add a custom model** adds a model by its id. If KPMR doesn't list it, enter its inputs and outputs, limits, prices and the API format Kaeso sends it. An id can't be `.` or `..` or have either between slashes, because a URL would drop that part.

For one of your organization's [custom providers](custom-providers.md#add-its-models), the dialog lists the model ids the provider's own listing names instead. It fills in the limits, capabilities and prices it finds, and you check them or enter what is missing ([prices from the listing](custom-providers.md#prices-from-the-listing)).

The install keeps KPMR's data current by itself, asking for changes about every minute by default ([how often](../kpmr/sync.md#how-often-the-gateway-asks)), and instance admins see its state under [System](instance-administration.md#check-the-system). A model that KPMR stops listing stays in the catalogue with its last known values, marked **No longer listed**. A model that KPMR marks deprecated is marked **Deprecated**, and one with a shutdown date **Shuts down** with the day; the **Retiring** tab shows who still calls them and moves them to their replacements ([model lifecycle](../concepts/model-lifecycle.md)).

## Find a model

The **Catalogue** tab groups models by provider. Narrow it to one provider, to a capability such as **Tool calling** or **Image input**, by **Status** to the models the provider doesn't serve (**Unavailable**) or KPMR deprecated or no longer lists, or with **Only overridden** to models with values changed in this project. After **Check availability** finds unavailable models, **Show them** in its notice lists them. On a phone, these filters and the sort menu sit under **Filters**, and the filters that are set stand below it: tap one to remove it. The sort menu orders each provider's models by **Model id**, **Input price** or **Newest release**.

With the right to see usage, each model shows its requests of the last 30 days, and with the right to see costs what they cost. These figures show in a window at least 1,280 pixels wide; from 1,440 pixels a line of the last 14 days joins them. On a phone each model shows its cost, or its requests without the right to see costs.

## Availability

A model in the catalogue isn't always one the provider serves to the project's provider key. The provider may have retired it, or the key may have no access to it. The list marks such models **Unavailable**, and each model's sheet shows its **Availability**:

| Availability | Meaning |
| --- | --- |
| Available | The provider served it at the last check or request |
| Unavailable | The provider said it doesn't serve it to this key |
| Not checked | Nothing has said so yet, or a provider key of the organization changed since |

Choose **Check availability** to ask each model's provider, with the project's provider key. Kaeso marks a model unavailable only when the provider answers "not found" and its model listing confirms the model is missing. A transcription model missing from the listing stays as it was, since some providers, such as SpaceX, list no transcription models. When Kaeso can't check a model, the model keeps its availability, and the report says why. For example, the project has no key for that provider, or the provider refused the key, even when only its model listing refused it.

Requests update availability too. When the provider answers a request with "not found" and its listing confirms it, the model becomes unavailable, and the app gets an [error that says so](../api/errors.md). When a request for an unavailable model succeeds, the model becomes available again. Each answer counts only for the provider key that got it.

An unavailable model stays in the catalogue, and Kaeso answers requests for it with that error without calling the provider. Requests never go to another model. The model API's list of models (`GET /v1/models`) leaves it out.

To fix it, give the provider key access to the model, or remove the model from the catalogue. Every five minutes, Kaeso lets one request through to the provider to ask again. Once the key has access, the model becomes available again by itself, or at once when you choose **Check availability**. The audit log records every check.

## Change a model's values

A model's sheet shows the **Values in use**, each with where it comes from: KPMR, an override in this project, or for prices the project's own price. **Edit overrides** changes the values for this project only, and **Reset to KPMR** returns a value to the source. Prices are set under [Prices](#prices): **Change price** in the sheet opens them on the model. If someone else changed the model after its sheet loaded, saving says so and loads the current values, so you can make your change again. **Try in Playground** in the sheet of a model the Playground can call opens the [Playground](playground.md) on it. Its aliases open their route editors, and **See requests** and **History** open the model's requests and its audit events.

- **Display name.** The name the console shows.
- **Inputs, outputs.** Inputs: text, images, PDF, audio and video. Outputs: text, images, audio and embeddings. When KPMR doesn't know them, they stay empty and Kaeso refuses no input or output; the provider answers.
- **Context, output limit.** The model's token limits. A custom embeddings model has no output limit ([custom providers](custom-providers.md#add-an-embeddings-model)).
- **Input, output, cache read, cache write and one-hour cache write prices.** Per million tokens, KPMR's or the project's [own](#prices), shown in the organization's currency; Kaeso costs them in US dollars at the latest ECB rate ([currencies](../concepts/currencies.md#prices)). Usage and budgets use the prices in force when a request is made. The cache write price is the five-minute one. Writes to Anthropic's one-hour cache cost the one-hour cache write price, which KPMR sets where the provider documents one, such as twice the input price for Anthropic's models. Without it, or when the project sets its own input price, they cost twice the input price.
- **Price per web search.** What each web search the provider runs costs on top of the tokens, such as $0.01: KPMR's, or the one you set in a custom model's form or with **Change price**. Without one, the log entry of a request that searched can only show what the tokens cost, and leads to this price ([errors and costs](read-a-request.md#errors-and-costs)). Setting it later leaves earlier requests as they are, because the prices in force when a request is made count.
- **Long-context prices.** The prices KPMR lists for long prompts, such as **Above 272K: $20.00 / $75.00** for input and output. When a request's prompt, cached tokens included, is longer than that many tokens, all of the request's tokens cost these prices, output included, in usage and budgets alike. A price a tier leaves out is the model's own. The project's own input, output, cache read or cache write price turns KPMR's long-context prices off, so its price holds for every prompt.
- **Audio input and audio output prices.** The prices KPMR lists for audio tokens, such as a transcribe model's audio input.
- **Image input, image output and image cache read prices; prices per unit.** The prices KPMR lists for image tokens, and per image, megapixel, character, second, minute, hour or video, such as **$0.04 per image of output (low, 1K)**, **$0.143 per video of output (720p, 5 s long)** or **$0.392 per second of output (pro, with sound, with voice control)**. A price can name a mode, a style, voices, an input video, a pixel limit or clips longer than a length, and some count video tokens or a realtime session's seconds. Image tokens a provider reports cost the image prices, and images cost the prices per unit, in usage and budgets alike; a price the provider publishes only as an estimate says so. The project's own token price without them turns KPMR's off, except the price per web search. A custom image model, whose outputs are images and not text, needs its inputs, outputs and a price per unit or an output price.
- **Sends as.** The API format Kaeso calls the model with: Anthropic Messages, OpenAI Chat Completions, OpenAI Responses, OpenAI Embeddings, Gemini API, Gemini Embeddings or ElevenLabs. For Gemini Enterprise Agent Platform, a new custom model starts with the format of its family ([provider notes](../concepts/provider-notes.md)). Left empty, a request in a format the provider serves the model in natively, such as an Anthropic app's request to DeepSeek, goes in that format as it came ([supported providers](../concepts/supported-providers.md#columns)).
- **Tool calling, reasoning, structured output.** What the model supports. Kaeso refuses a request that needs one only when the model is known not to have it; when KPMR doesn't know, the request goes to the provider, which answers.
- **Temperature.** Whether the model takes `temperature`.
- **Forced tool choice.** Whether the model takes `tool_choice` set to `required`, `any` or a named tool. Kaeso refuses such requests for a model that doesn't, before it calls the provider.
- **Adaptive thinking, efforts.** How the model's reasoning is turned on, and the efforts it takes.
- **Thinking binding.** Whether an Anthropic model checks that replayed thinking comes from the same conversation. For such a model, Kaeso asks Anthropic to drop thinking that apps in other formats send back changed, instead of failing the request.
- **Timeout.** How many seconds a request to this model may take. Empty uses the install's request timeout.
- **Provider model ID.** The ID Kaeso sends to the provider instead of the model's ID, such as the name of an Azure deployment when it isn't the model's ID. Logs and usage keep the model's ID. Empty sends the model's ID.
- **Released.** The model's release date.

## Prices

**Models** › **Prices** lists what the project pays for each model per million tokens, the project's price where it set one and KPMR's otherwise, with KPMR's beside it ([project prices](../concepts/currencies.md#project-prices)).

- **Set price** takes a model, its prices per million tokens and per web search in any currency with a rate, a percentage of KPMR's price for the prices left empty, a start (now or the start of a later day) and a note. **Every model** sets a percentage for the prices of a provider's models that have no percentage of their own. Long-context prices and those per any other unit are set through the Platform API or `kaeso price set --body`; a new price from the dialog keeps those of the one in force.
- A model's price opens its **Versions**, each with who set it, when and its note. **Change price** sets a new version, **Remove price** returns the model to KPMR's price from a start you pick, and **Cancel scheduled price** takes back one that hasn't started.
- **KPMR changed** marks a price whose KPMR price moved since the project set it; the project's price holds.
- **Export CSV** downloads the prices in force and scheduled, without long-context and unit prices, versions that set only those, and scheduled removals. **Import CSV** sets every price in such a file at once and leaves the lines that repeat a price the project has, so a file exported and imported again changes nothing; one bad line imports none. A new price keeps the long-context and unit prices of the one in force, the price per web search among them, unless the line has prices in another currency. The columns are `provider`, `model_id`, `starts_at`, `percent`, `currency`, the token prices from `input_price` to `output_audio_price`, and `note`.

Changing prices needs **Manage prices** (`prices.manage`); everyone who sees the models sees their prices. A custom model gets its first prices when it is created.

## Decision models

A decision model answers typed questions at `/v1/decisions`, `/v1/systemone` and `/v1beta/decisions` ([Decisions API](../api/decisions.md)). The add dialog marks such models **Decisions**, and **Add every current** model leaves out models that only make decisions; add them one by one. A model's sheet lists under **Decisions** whether it only makes decisions, the question types it answers and its limits. For a custom model on a provider with a decisions API, choose **Decisions** under **Outputs**; it then needs only its inputs and its input price. The [Playground](playground.md#ask-decision-models) asks them typed questions too.

## Remove a model

Choose **Remove from catalogue** in a model's sheet. Kaeso refuses requests for the model from then on, and model lists that name it lose it. Aliases that route only to it are deleted; routes that also use other models skip it.

## Create an alias

An alias is the project's own name for a model, such as `fast`. Its route picks the model that answers, with fallbacks, conditions and splits. [Aliases and model names](aliases.md) shows how to create and test one, how Kaeso finds the model a request names, and how model lines follow a family's newest model.

## Next steps

- [Calling models](../get-started/calling-models.md): Call the models in your catalogue from an app.
- [Aliases and model names](aliases.md): Give models names of your own, with routes and fallbacks.
- [Limits and budgets](limits-and-budgets.md): Cap the requests, tokens and spending of a project or a key.
- [Playground](playground.md): Compare models side by side before you choose one.

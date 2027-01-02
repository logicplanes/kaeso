---
title: Custom providers
description: Add a server of your own, such as a self-hosted vLLM or an internal proxy, as a provider of your organization.
order: 18
---

A custom provider is a server your organization adds itself, such as a self-hosted vLLM, Ollama, LM Studio, TGI or SGLang, or an internal proxy. Kaeso calls it in the API formats it already translates. Apps reach its models like those of any [supported provider](../concepts/supported-providers.md), from any format and with the same rules.

## Add a custom provider

1. On **Providers**, open **Custom providers** and choose **Add custom provider**.
2. Choose what runs the server, such as **vLLM**, **Ollama** or **LM Studio** ([server software](model-servers.md#server-software)), or **Other server or proxy**.
3. Enter the server's **Base URL**, such as `https://vllm.example.com/v1`, and its **API key**. Leave the key empty for a server that takes none.
4. Choose **Detect settings**. Kaeso asks the server how to call it ([what Kaeso detects](#what-kaeso-detects)).
5. Check what Kaeso found: the **Name**, the **Id**, the **Base URL**, the **Server**, the **API format** and **Other API formats**, whether it **Also serves embeddings** or **Counts tokens**, and how it takes its **Key**. Change anything that's wrong.
6. Choose **Add custom provider**. Kaeso checks the settings you changed with the server, then adds the provider and saves the key as its provider key.

Without the right **Add provider keys**, Kaeso uses the key only to detect the settings; someone with the right adds it under **Provider keys** ([provider keys](provider-keys.md)). Last, add the provider's models to a project ([add its models](#add-its-models)).

The **Id** starts from the server's host, or from its software's name for an address such as `localhost`, `10.0.0.5` or `host.docker.internal`, and follows the name until you change it. Model names start with it, such as `research-vllm/llama-3.3-70b`, and it never changes. An id is lowercase letters and digits with single hyphens between them, at most 40 characters. It can't be the id of a built-in provider, or of a provider listed in [KPMR](../kpmr/index.md), because Kaeso may add that provider later. Each organization has its own ids, so two organizations can both have a `research-vllm`.

Kaeso appends the format's path to the base URL, such as `/v1/chat/completions`, as it does for every provider. So it drops a trailing `/v1` or a pasted endpoint, such as `/v1/chat/completions`, and adds `https://` to an address without a scheme. A path before `/v1` stays: `https://proxy.example.com/llm/v1` gets requests at `https://proxy.example.com/llm/v1/chat/completions`. A server whose API doesn't live under `/v1` can't be added yet; only [decisions](#decisions) take a path of their own.

## What Kaeso detects

Kaeso finds the settings with requests that cost nothing. It asks the server's model listing, `GET /v1/models`, with the key as `Authorization: Bearer` and as `x-api-key`. Then it sends an empty body to each format's path, which a server refuses before it generates or bills anything.

| Setting | How Kaeso finds it |
| --- | --- |
| Key | The style the model listing accepts; a listing in Anthropic's form prefers `x-api-key`. Without a key, **No key**. |
| API format | The listing's form and the path that answers: `/v1/chat/completions`, `/v1/responses` or `/v1/messages`. A server with Chat Completions gets it, even when it also has Responses. A server that lists its models in Anthropic's form gets Messages. It gets Chat Completions when that path answers and its listing in OpenAI's form says, in `supported_endpoint_types`, that some of the models take only Chat Completions and none only Messages. |
| Other API formats | Which of the other paths answer with the same key. When some refuse `x-api-key` and more of them take `Authorization: Bearer`, Kaeso uses that for all. |
| Also serves embeddings | Whether `/v1/embeddings` answers. |
| Counts tokens | Whether `/v1/responses/input_tokens` or `/v1/messages/count_tokens` answers, for Responses and Messages. |
| Server | Only for **Other server or proxy**: the owner the model listing names, such as `vllm` or `sglang`, the `server` header, such as llama.cpp's, or a GET that costs nothing to an endpoint of the software's own: `/api/version` for Ollama, `/info` for Text Generation Inference and `/version` for LocalAI. Without a match, **Other server or proxy**. |
| Models | The ids the listing names, with the context window and output limit it gives. |

A server without a model listing is found by the path that answers. When Kaeso can't reach the server, the server refuses the key, or it answers in no format Kaeso speaks, the dialog says so beside the field to fix, and nothing is added.

## Pick the format

Kaeso picks the format it detects. When you change it, choose the format your server answers in:

| Your server | API format |
| --- | --- |
| vLLM, Ollama, LM Studio, TGI, SGLang and most OpenAI-compatible servers | OpenAI Chat Completions |
| A server or proxy with OpenAI's `POST /v1/responses` | OpenAI Responses |
| A server or proxy with Anthropic's `POST /v1/messages` | Anthropic Messages |

A server can answer in more than one format ([a gateway with several formats](#a-gateway-with-several-formats)). Besides the formats, you say what else it serves:

- **Also serves embeddings.** On when the server answers `POST /v1/embeddings` in OpenAI's format. Its embeddings models then serve `/v1/embeddings`.
- **Counts tokens.** Only Responses and Messages have an endpoint for token counts, `/v1/responses/input_tokens` and `/v1/messages/count_tokens`. Keep it on only when your server answers it. With several formats, each has a switch of its own. While it's off, Kaeso answers count requests for its models with its own estimate ([token counts](../concepts/providers.md)).

For **Other server or proxy**, Kaeso speaks the plain format. It knows how each built-in provider differs from its format, such as fields Mistral refuses, but it can't know that of your server. A field your server doesn't take comes back as your server's own error. For the software Kaeso knows, it adapts requests as it does for a built-in provider ([server software](model-servers.md#server-software)). A field the format can't carry is refused as for any provider ([what Kaeso refuses](../concepts/format-translation.md#what-kaeso-refuses)).

### A gateway with several formats

A gateway often answers in more than one format, such as Anthropic Messages for its Claude models and OpenAI Chat Completions for the others. Tick the others under **Other API formats**. All formats share the base URL and the way the key is sent, so a server that takes its key in another way for one of them needs a second custom provider for that one.

Each model says under **Sends as** which format Kaeso sends it in, whatever format the app uses. A model you add starts with the provider's **API format**. When the provider's list says in `supported_endpoint_types` which formats a model takes, it starts with one of those: Claude models with Anthropic Messages, the others with the first the provider has.

When you choose another **API format**, the models that were sent in the old one move to the new one, in every project, and the audit log says how many. If the new one was ticked under **Other API formats**, the old one takes its place there and no model moves.

To turn off one of the **Other API formats**, first change the models that are sent in it. Until then, Kaeso refuses the change and names one of them.

## Media APIs

A custom provider can also serve OpenAI's media APIs at its base URL. Turn each on that your server answers; Kaeso then sends that API's requests for the provider's models there, in OpenAI's own format:

| Switch | Your server answers | Apps call |
| --- | --- | --- |
| **Serves images** | `POST /v1/images/generations` and `/v1/images/edits` | the [Images API](../api/images.md) |
| **Serves speech** | `POST /v1/audio/speech` | the [Audio API](../api/audio.md)'s speech |
| **Serves transcriptions** | `POST /v1/audio/transcriptions` and `/v1/audio/translations` | the Audio API's transcriptions and translations |
| **Serves videos** | OpenAI's Videos API under `/v1/videos` | the [Videos API](../api/videos.md) |

A new provider for server software Kaeso knows starts with the APIs that software documents: LocalAI with images, speech and transcriptions, Xinference with images, speech and transcriptions, and vLLM with transcriptions. Detection never tries them, since a test request would make an image or a sound. With an API off, Kaeso refuses the provider's models for it with 400 and says an admin turns it on. A media model of a custom provider needs its modalities and a price per unit, such as per image or per minute of audio ([add its models](#add-its-models)).

## Decisions

A custom provider can also make decisions: answer yes/no, choice and score questions ([Decisions API](../api/decisions.md)). Detection never turns decisions on, because finding out means asking a question, which a hosted server bills. Turn on **Serves decisions** and say how your server takes them:

- **Decisions format.** **System One**, TypeSafe's format with a `state` and a map of `questions`, or **OpenAI Decisions**, with an `input` and a list of `questions`.
- **Decisions path.** Where under the base URL Kaeso sends them. It starts as `/v1/systemone` or `/v1/decisions`, and any path works, such as `/decisions/v1/systemone`.
- **Images.** For System One only: **In an assets map**, as TypeSafe takes them; **In the state**, as image parts, as OpenRouter and Perplexity take them; **In an images list**, a top-level `images` list of data URLs, as Cloudflare, vLLM and llama.cpp take them; or **No images**, which refuses requests with images before anything is sent. OpenAI Decisions has its own place for images.

Apps then call the provider's decision models in any of the three formats, at `/v1/decisions`, `/v1/systemone` or `/v1beta/decisions`, and Kaeso writes each request in the format you chose. Add such a model with **Decisions** under **Outputs**, its inputs and its input price ([decision models](models-and-aliases.md#decision-models)). While decisions are off, such a model can't be added, and requests for one fail with 400: "The custom provider `…` has no Decisions API turned on; an org admin turns it on under Providers."

| Server | Decisions format | Decisions path | Images |
| --- | --- | --- | --- |
| vLLM 0.32 or later | System One | `/v1/systemone` | In an images list |
| llama.cpp | System One | `/v1/systemone` | In an images list |
| Ollama 0.35 or later | System One | `/v1/systemone` | No images |
| LM Studio 0.4.26 or later | System One, or OpenAI Decisions at `/v1/decisions` | `/v1/systemone` | No images |
| Nace (Drex) | System One | `/v1/systemone` | In an assets map |
| Liquid | System One | `/decisions/v1/systemone` | In an images list |
| Inception (Mercury Decide) | System One | `/v1/decisions` | No images |

A row with **No images** is a server whose place for images Kaeso doesn't know yet; requests with images are refused rather than sent where the server would drop them. Microsoft Foundry serves Microsoft-Decision-1 in System One at `/providers/microsoft/v1/systemone`, with the deployment's name as the model id and no images. It takes its key only in an `api-key` header or as a Microsoft Entra ID token, and a custom provider can send neither yet, so Foundry can't be added.

## Server software

A custom provider that names its **Server**, such as Ollama, vLLM or llama.cpp, has that software's differences handled on every request. [Self-hosted model servers](model-servers.md) lists the servers Kaeso knows, their ports and keys, and how to reach a server on the gateway's machine.

## What Kaeso can't know

KPMR knows nothing about your server, and a model listing names few of a model's values. When you add a model, Kaeso fills in what it can find, and you give the rest:

- **Prices.** Input and output prices, cache prices if the server reports cached tokens, and a price per web search if the model searches the web. For a provider that names its [server software](model-servers.md#server-software), they start at `0`, because the software charges nothing per token; set your own to charge budgets for the hardware. For a gateway that names prices in its model listing, Kaeso fills those in ([prices from the listing](#prices-from-the-listing)). It never fills in a price from KPMR, because that is another provider's. It charges every request at these prices and holds budgets to them ([limits and budgets](limits-and-budgets.md)). Set `0` for a server you don't pay per token.
- **Limits.** The context window and the output limit, from the model listing or else from the model of the same name in KPMR. The listing gives the output limit as OpenRouter writes it (`max_completion_tokens`, also under `top_provider`). It gives the context window as OpenRouter and LM Studio write it (`context_length`), as vLLM, SGLang and TabbyAPI write it (`max_model_len`), as llama.cpp does (`meta.n_ctx`, the context the server runs with) and as Docker Model Runner does (`dmr.context_window`). Kaeso uses them for budgets and to fill in the output limit that Messages requires.
- **Capabilities.** Inputs, outputs, tool calling, reasoning, structured output, temperature and effort levels, from the model of the same name in KPMR. Kaeso refuses a request that needs a capability the model doesn't have before it calls your server.

These values stay as you set them. Nothing updates them later.

### Prices from the listing

Kaeso reads prices in one form, the one of [OpenRouter's model list](https://openrouter.ai/docs/api-reference/models/get-models), which gateways such as OrcaRouter use too: `pricing.prompt` and `pricing.completion` as decimal text, in US dollars per token. With them come the cache prices, the price per web search from `web_search`, in US dollars per search, and higher prices for long prompts from `overrides` or `tiers`. Under each value it took over, the dialog says that it is from the provider's list. You can change every one before you add the model.

A price in the wrong unit would be a wrong bill, so Kaeso takes no price when the unit is in doubt:

- The prices are numbers instead of text, the entry names a unit or a currency other than US dollars, or a price is `-1`, which stands for one that varies.
- One model of the list would cost more than $1,000 per million tokens. The list then counts in another unit, and none of its prices is taken.
- The price is more than 50 times above or below the price of the same model in KPMR, or `0` for a model that costs something there. When that holds for most models KPMR knows, none of the list's prices is taken.
- The model has a price per request that isn't 0.

A price per web search alone is left out when it isn't text, is `0` or `-1`, or is above $1, which stands for a thousand searches.

Some lists have more prices, such as for the images a model makes or by the hour of the day. Kaeso names those it can't count.

## Add its models

On a project's **Models** page, choose **Add models**. Custom providers are in the provider list next to the built-in ones. Choose yours, and the dialog asks the server's model listing, `GET /v1/models`, with the project's key. It lists the ids the server names that the catalogue doesn't have yet.

Choose an id, or **Type a model id**, then check the model's values. Kaeso fills in the limits the listing gives, and the values of the model KPMR lists under the same name, ignoring case and an owner before the `/`: `meta-llama/Llama-3.3-70B-Instruct` takes those of `meta-llama/llama-3.3-70b-instruct`. You check the prices, or enter them where the listing names none. For a provider that names its server software they start at `0`. When the listing fails, the dialog says why and you type the id. Adding models needs the right **Manage models** in the project ([models and aliases](models-and-aliases.md)).

Apps then call the model by its name, with the provider's id in front:

```bash tab="curl"
curl https://kaeso.example.com/v1/chat/completions \
  -H "Authorization: Bearer $KAESO_API_KEY" \
  -H "content-type: application/json" \
  -d '{
    "model": "research-vllm/llama-3.3-70b",
    "messages": [{"role": "user", "content": "Write a haiku about gateways."}]
  }'
```

```python tab="Python"
import os
from openai import OpenAI

client = OpenAI(
    base_url="https://kaeso.example.com/v1",
    api_key=os.environ["KAESO_API_KEY"],
)
completion = client.chat.completions.create(
    model="research-vllm/llama-3.3-70b",
    messages=[{"role": "user", "content": "Write a haiku about gateways."}],
)
print(completion.choices[0].message.content)
```

```ts tab="TypeScript"
import OpenAI from "openai";

const client = new OpenAI({
  baseURL: "https://kaeso.example.com/v1",
  apiKey: process.env.KAESO_API_KEY,
});
const completion = await client.chat.completions.create({
  model: "research-vllm/llama-3.3-70b",
  messages: [{ role: "user", content: "Write a haiku about gateways." }],
});
console.log(completion.choices[0].message.content);
```

The reply's `kaeso-provider` header, the request logs and usage name the provider by its id. The install's metrics count all custom providers as `custom`.

### Add an embeddings model

A provider that **Also serves embeddings** answers `/v1/embeddings` with its embeddings models. Add one like any other model and set its **Outputs** to **Embeddings** and **Sends as** to **OpenAI Embeddings**. It needs its inputs, its context and its input price, and no output limit; set the output price to `0`. Through the [Platform API](../api/platform-api.md), the same model is:

```bash
curl -s "https://kaeso.example.com/platform/v1/orgs/$ORG/projects/$PROJECT/models" \
  -H "Authorization: Bearer $KAESO_PLATFORM_KEY" \
  -H "content-type: application/json" \
  -d '{
    "provider": "research-vllm",
    "model_id": "bge-m3",
    "custom": true,
    "overrides": {
      "input_modalities": ["text"],
      "output_modalities": ["embedding"],
      "context_limit": 8192,
      "input_price": "0",
      "output_price": "0",
      "egress_dialect": "openai_embeddings"
    }
  }'
```

## Addresses Kaeso reaches

Kaeso checks the address of every connection to a custom provider after DNS resolution, not only when you add it. It refuses private, loopback, link-local and cloud metadata addresses, such as `10.0.0.5`, `127.0.0.1` and `169.254.169.254`, unless the install allows the network. Plain `http` reaches only the networks the install allows. Kaeso follows no redirects from a custom provider and calls it without a proxy.

Adding a provider at such an address fails with "`base_url` points to an address this install does not allow." For `localhost` and `host.docker.internal`, Kaeso says what works instead ([reach a server on the gateway's machine](model-servers.md#reach-a-server-on-the-gateways-machine)). When an address stops being allowed later, its requests fail with 502: "The custom provider `…` is at an address this install does not allow; ask its operator." Operators allow networks with `KAESO_CUSTOM_PROVIDERS_ALLOWED_NETWORKS` ([configuration](../self-hosting/configuration.md#custom-providers)).

> [!WARNING]
> Whoever can manage custom providers decides where Kaeso sends the provider's keys and your apps' prompts. Give the right only to people you'd trust with those.

## Change or delete a custom provider

Choose a provider to open its sheet: its server, base URL, API formats, how its key is sent, what else it serves and how many keys and models it has. A provider's menu has **Edit** and **Delete**. Editing changes everything but the id. A new base URL, key style or format resets the [availability](models-and-aliases.md#availability) of its models to **Not checked**. Before a provider can take **No key**, delete its keys.

Deleting a provider also deletes its provider keys and its models in every project's catalogue, with their aliases. Requests for those models fail from then on. The dialog says how many keys and models in how many projects go, and the audit log keeps what was removed.

## Move to the built-in provider

Kaeso may add a built-in provider for a service you call as a custom one, as it did for Hetzner and OrcaRouter. Both can run side by side, so you can move one step at a time and lose nothing:

1. Let apps name the models by an [alias](aliases.md) or with the provider in front, such as `my-hetzner/zai-org/GLM-5.3`. While two providers have a model with the same id, a request that names only the id fails with 400.
2. On **Providers**, add a key for the built-in provider. The key you use today works.
3. In each project, [add the built-in provider's models](models-and-aliases.md#add-models). Their prices, limits and effort levels come from [KPMR](../kpmr/index.md), so you no longer enter them; if you had set prices of your own, such as a discount, set them again.
4. Add the new models wherever the old ones or the custom provider are named: the model access of keys, members, [groups](groups.md) and service accounts, and [limits and budgets](limits-and-budgets.md). A limit that names only the custom provider goes when you delete it.
5. Change the aliases to the new models, or put the new model first and keep the old one as its fallback until you are sure. Apps that name the provider change `my-hetzner/…` to `hetzner/…`.
6. When the [request log](request-logs.md) shows no more requests for the custom provider, delete it.

An OrcaRouter you added as a custom provider, for example with the id `orca-router`, moves the same way, with the key you already have. The built-in provider sends each model in the format that suits it, so one provider replaces the two you may have added for two formats.

Requests, usage and costs from before keep the custom provider's name. A built-in provider refuses fields its API takes without acting on them, which a custom provider passes on; the [provider notes](../concepts/provider-notes.md) name them.

## When Kaeso adds a provider with the same id

A later release of Kaeso may add a built-in provider whose id your organization already uses. Inside your organization, your custom provider keeps the id: its keys and requests still go to your server, never to the new provider. The list marks it **Replaces** with the built-in provider's name.

To use the built-in provider instead, delete your custom provider, then add keys and models for the built-in one.

## Rights

| Action | Right |
| --- | --- |
| See custom providers and their base URLs | **View custom providers** |
| Add, edit and delete custom providers | **Manage custom providers**, with a recent sign-in |

Owners and admins hold both, and developers and auditors can view. Everyone in the organization sees a custom provider's name in provider lists, but not its base URL. If the install turns custom providers off, the organization keeps them, but requests to their models fail with "Custom providers are turned off on this install, so `…` cannot be called."

## Next steps

- [Provider keys](provider-keys.md): Add the key your custom provider takes.
- [Models and aliases](models-and-aliases.md): Add its models to a project with their prices and limits.
- [Configuration](../self-hosting/configuration.md#custom-providers): Allow the networks custom providers may reach.

<div align="center">
  <br>
  <a href="https://kaeso.app">
    <picture>
      <source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/logicplanes/kaeso/dev/.github/assets/kaeso-logo-dark.svg">
      <img alt="Kaeso" src="https://raw.githubusercontent.com/logicplanes/kaeso/dev/.github/assets/kaeso-logo-light.svg" width="300">
    </picture>
  </a>
  <h3>The open-source AI gateway you run yourself</h3>
  <p>
    <a href="https://kaeso.app">Website</a> ·
    <a href="https://docs.kaeso.app">Docs</a> (<a href="https://docs.kaeso.app/de">de</a>, <a href="https://docs.kaeso.app/zh-CN">中文</a>) ·
    <a href="https://demo.kaeso.app">Live demo</a> ·
    <a href="https://kaeso.app/benchmarks">Benchmarks</a> ·
    <a href="https://kaeso.app/articles">Articles</a> ·
    <a href="CHANGELOG.md">Changelog</a>
  </p>
  <br>
</div>

<a href="https://kaeso.app/benchmarks/0.12.7">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/logicplanes/kaeso/dev/.github/assets/numbers-dark.svg">
    <img alt="53 providers behind one API, 8,407 requests per second on two cores with request logs off, 1.7 ms added at p99 with 16 clients, MIT licensed with no paid edition" src="https://raw.githubusercontent.com/logicplanes/kaeso/dev/.github/assets/numbers-light.svg" width="100%">
  </picture>
</a>

<p align="center"><sub>Kaeso 0.12.7 with request logs off, against a mock provider. <a href="https://kaeso.app/benchmarks/0.12.7">The benchmark</a>.</sub></p>

<br>

<a href="https://demo.kaeso.app">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/logicplanes/kaeso/dev/.github/assets/demo-dark.gif">
    <img alt="The Kaeso console: Overview shows the day; an Anthropic key is added under Providers, beside Google AI Studio, OpenAI, DeepSeek and Mistral; a terminal sends a request for Claude Sonnet 5.6 to Kaeso's address, and it appears in the live request log with its tokens and its cost" src="https://raw.githubusercontent.com/logicplanes/kaeso/dev/.github/assets/demo-light.gif" width="100%">
  </picture>
</a>

## Run

**On a server**, with Docker:

```sh
curl -fsSL https://kaeso.app/install.sh | sh
```

Kaeso starts with PostgreSQL, ClickHouse and Valkey, then prints the link that creates the first user ([quick start](https://docs.kaeso.app/get-started/quick-start)).

**On a platform:**

<p>
  <a href="https://render.com/deploy?repo=https://github.com/logicplanes/kaeso/tree/prod"><picture><source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/logicplanes/kaeso/dev/.github/assets/badges/deploy-to-render-dark.svg"><img alt="Deploy to Render" src="https://raw.githubusercontent.com/logicplanes/kaeso/dev/.github/assets/badges/deploy-to-render-light.svg"></picture></a>
  <a href="https://cloud.digitalocean.com/apps/new?repo=https://github.com/logicplanes/kaeso/tree/prod&refcode=881255e24b11"><picture><source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/logicplanes/kaeso/dev/.github/assets/badges/deploy-to-digitalocean-dark.svg"><img alt="Deploy to DigitalOcean" src="https://raw.githubusercontent.com/logicplanes/kaeso/dev/.github/assets/badges/deploy-to-digitalocean-light.svg"></picture></a>
  <a href="https://console.aws.amazon.com/cloudformation/home#/stacks/create/review?templateURL=https%3A%2F%2Fkaeso-cloudformation.s3.amazonaws.com%2Flatest%2Fquick-server.yaml&stackName=kaeso"><picture><source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/logicplanes/kaeso/dev/.github/assets/badges/launch-on-aws-dark.svg"><img alt="Launch on AWS" src="https://raw.githubusercontent.com/logicplanes/kaeso/dev/.github/assets/badges/launch-on-aws-light.svg"></picture></a>
  <br>
  <a href="https://portal.azure.com/#create/Microsoft.Template/uri/https%3A%2F%2Fraw.githubusercontent.com%2Flogicplanes%2Fkaeso%2Fprod%2Fdeploy%2Fazure%2Fquick-server.json/createUIFormUri/https%3A%2F%2Fraw.githubusercontent.com%2Flogicplanes%2Fkaeso%2Fprod%2Fdeploy%2Fazure%2FcreateUiDefinition.json"><picture><source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/logicplanes/kaeso/dev/.github/assets/badges/deploy-to-azure-dark.svg"><img alt="Deploy to Azure" src="https://raw.githubusercontent.com/logicplanes/kaeso/dev/.github/assets/badges/deploy-to-azure-light.svg"></picture></a>
  <a href="https://shell.cloud.google.com/cloudshell/editor?cloudshell_git_repo=https://github.com/logicplanes/kaeso&cloudshell_git_branch=prod&cloudshell_workspace=deploy/gcp/quick-server"><picture><source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/logicplanes/kaeso/dev/.github/assets/badges/open-in-cloud-shell-dark.svg"><img alt="Open in Google Cloud Shell" src="https://raw.githubusercontent.com/logicplanes/kaeso/dev/.github/assets/badges/open-in-cloud-shell-light.svg"></picture></a>
  <a href="https://docs.kaeso.app/self-hosting/platforms/kubernetes"><picture><source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/logicplanes/kaeso/dev/.github/assets/badges/install-on-kubernetes-dark.svg"><img alt="Install on Kubernetes" src="https://raw.githubusercontent.com/logicplanes/kaeso/dev/.github/assets/badges/install-on-kubernetes-light.svg"></picture></a>
</p>

Also on [Railway](https://docs.kaeso.app/self-hosting/platforms/railway), [Fly.io](https://docs.kaeso.app/self-hosting/platforms/fly), [Coolify](https://docs.kaeso.app/self-hosting/platforms/coolify), [Dokploy](https://docs.kaeso.app/self-hosting/platforms/dokploy) and [CapRover](https://docs.kaeso.app/self-hosting/platforms/caprover).

<sub>The DigitalOcean button carries a referral code; [its guide](https://docs.kaeso.app/self-hosting/platforms/digitalocean) also has the path without one.</sub>

**On your own computer**, the [Kaeso app](https://kaeso.app/desktop) for Mac, Windows and Linux sets it up and runs it, without a terminal. It needs Docker too, and says where to get it.

<p>
<a href="https://kaeso.app/desktop">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/logicplanes/kaeso/dev/apps/docs/content/en/console/images/mac-app-setting-up.dark.webp">
    <img alt="The Kaeso app for Mac sets up a Kaeso: Docker runs, the newest version is found, and the download shows how long it still takes" src="https://raw.githubusercontent.com/logicplanes/kaeso/dev/apps/docs/content/en/console/images/mac-app-setting-up.webp" width="100%">
  </picture>
</a>
</p>

## Connect

Apps keep their OpenAI, Anthropic, Gemini or ElevenLabs SDK and change the address:

```python
from openai import OpenAI
client = OpenAI(base_url="https://kaeso.example.com/v1", api_key="sk-kso-…")
print(client.responses.create(model="claude-haiku-5-5", input="Hello").output_text)
```

Kaeso [translates](https://docs.kaeso.app/concepts/format-translation) for each of the [53 providers](https://docs.kaeso.app/concepts/supported-providers) and for [your own models](https://docs.kaeso.app/console/model-servers) on vLLM, Ollama, LM Studio or llama.cpp.

Claude Code, Codex, OpenCode and Gemini CLI connect through the `kaeso` command, each with a key of its own:

```sh
curl -fsSL https://kaeso.app/install-cli.sh | sh
kaeso setup --instance kaeso.example.com
```

The command itself needs no server and no Docker. [Homebrew and Windows](https://docs.kaeso.app/cli/install) have it too.

## Route

An app asks for `support`, and the [route](https://docs.kaeso.app/concepts/alias-routes) picks the model: by condition, by share, and the next one when a provider fails.

<p>
<a href="https://docs.kaeso.app/concepts/alias-routes">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/logicplanes/kaeso/dev/.github/assets/route-dark.webp">
    <img alt="A route named support: requests of enterprise customers go to Claude Sonnet 5.5 and fall back to GPT-6 Sol; of the others, 80% of the callers get Claude Haiku 5.5 with GPT-5.4 mini behind it, and 20% GPT-5.4 mini" src="https://raw.githubusercontent.com/logicplanes/kaeso/dev/.github/assets/route-light.webp" width="100%">
  </picture>
</a>
</p>

## Measure

What every project, model and person costs, today, this month or since the start, down to the [single request](https://docs.kaeso.app/console/request-logs).

<p>
<a href="https://demo.kaeso.app">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/logicplanes/kaeso/dev/.github/assets/analytics-dark.webp">
    <img alt="Kaeso's Analytics: $194.00 in the last 30 days, 92% more than five weeks earlier, with a tile for each project and the models it used, sized by their cost" src="https://raw.githubusercontent.com/logicplanes/kaeso/dev/.github/assets/analytics-light.webp" width="100%">
  </picture>
</a>
</p>

Prices, limits and models come from [KPMR](https://kpmr.kaeso.app), the Kaeso Provider & Model Registry, which anyone can read without a key or an account.

## Control

- **[Budgets and rate limits](https://docs.kaeso.app/console/limits-and-budgets)**, hard or soft, per organization, project, member or key
- **[Guardrails](https://docs.kaeso.app/console/guardrails)** that mask secrets and personal data, or ask your own service
- **[Agent protection](https://docs.kaeso.app/console/agent-protection)** that slows down or stops a coding agent when it goes in circles
- **[MCP portal](https://docs.kaeso.app/concepts/mcp-portal)** with your MCP servers for claude.ai, ChatGPT and any other client
- **[Single sign-on](https://docs.kaeso.app/console/single-sign-on)**, SCIM, [roles](https://docs.kaeso.app/console/members-and-roles) and audit logs
- **[Prompts](https://docs.kaeso.app/console/prompts)**, [datasets](https://docs.kaeso.app/console/datasets) and [evals](https://docs.kaeso.app/console/evals), with versions and scores

All of it is under the MIT license. There is no paid edition.

## Speed

<p>
<a href="https://kaeso.app/benchmarks">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/logicplanes/kaeso/dev/.github/assets/benchmark-dark.svg">
    <img alt="Requests per second on two cores: Agentgateway 8,841; Kaeso 0.12.7 8,407; Kaeso with request logs on 6,646; GoModel 4,672; Bifrost 2,308; LiteLLM Rust 675; Portkey 665; LiteLLM Python 86" src="https://raw.githubusercontent.com/logicplanes/kaeso/dev/.github/assets/benchmark-light.svg" width="100%">
  </picture>
</a>
</p>

<sub>Requests per second on two dedicated cores with 64 clients, in BerriAI's <a href="https://github.com/BerriAI/ai-gateway-bench">ai-gateway-bench</a>; median of three rounds on 1 January 2027, run by Kaeso's author. <a href="https://kaeso.app/benchmarks/0.12.7">Settings, image digests, raw data and how to rerun it</a>.</sub>

Agentgateway 1.9.0 is ahead of Kaeso 0.12.7 at full load. Agentgateway and GoModel also deliver the first token sooner and need less memory, and Kaeso needs PostgreSQL and Valkey beside it. How Kaeso's own versions compare is under [benchmarks](https://kaeso.app/benchmarks).

## Trust

- Every image, chart and release file carries signed build provenance, and the updater installs nothing whose signatures don't match ([upgrades](https://docs.kaeso.app/self-hosting/upgrades)).
- Every TLS connection Kaeso opens prefers post-quantum key exchange ([post-quantum cryptography](https://docs.kaeso.app/self-hosting/post-quantum)).
- Every claim about another gateway links its source ([compare](https://kaeso.app/compare)).
- [OpenSSF Scorecard](https://scorecard.dev/viewer/?uri=github.com/logicplanes/kaeso), [OpenSSF Best Practices](https://www.bestpractices.dev/projects/15818), the [security policy](SECURITY.md) and the [security model](SECURITY_MODEL.md).

---

<p align="center">
  <a href="LICENSE">MIT</a> · <a href="https://github.com/logicplanes/kaeso/discussions">Discussions</a> · <a href="CONTRIBUTING.md">Contributing</a> · <a href="https://x.com/kaesoapp">X</a> · <a href="NOTICE.md">Notices</a>
  <br>
  <sub>The license covers neither the Kaeso name and logo nor other companies' names and logos, which belong to their owners; Kaeso is not affiliated with them. If one of them is yours, the <a href="NOTICE.md#if-a-mark-is-yours">Notices</a> say how to have it taken out.</sub>
</p>

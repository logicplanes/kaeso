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

<a href="https://kaeso.app/benchmarks/0.12.2">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/logicplanes/kaeso/dev/.github/assets/numbers-dark.svg">
    <img alt="53 providers behind one API, 8,100 requests per second on two cores with request logs off, 1.3 ms added at p99 with 16 clients, MIT licensed with no paid edition" src="https://raw.githubusercontent.com/logicplanes/kaeso/dev/.github/assets/numbers-light.svg" width="100%">
  </picture>
</a>

<p align="center"><sub>Kaeso 0.12.2 with request logs off, against a mock provider. <a href="https://kaeso.app/benchmarks/0.12.2">The benchmark</a>.</sub></p>

<br>

<a href="https://demo.kaeso.app">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/logicplanes/kaeso/dev/.github/assets/demo-dark.gif">
    <img alt="The Kaeso console: Overview shows the day; an Anthropic key is added under Providers, beside Google AI Studio, OpenAI, DeepSeek and Mistral; a terminal sends a request for Claude Sonnet 5.6 to Kaeso's address, and it appears in the live request log with its tokens and its cost" src="https://raw.githubusercontent.com/logicplanes/kaeso/dev/.github/assets/demo-light.gif" width="100%">
  </picture>
</a>

## Run

```sh
curl -fsSL https://kaeso.app/install.sh | sh
```

Kaeso starts with PostgreSQL, ClickHouse and Valkey on any Linux server or computer with Docker, then prints the link that creates the first user ([quick start](https://docs.kaeso.app/get-started/quick-start)). Or start it on a platform:

<p>
  <a href="https://render.com/deploy?repo=https://github.com/logicplanes/kaeso/tree/prod"><picture><source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/logicplanes/kaeso/dev/.github/assets/badges/deploy-to-render-dark.svg"><img alt="Deploy to Render" src="https://raw.githubusercontent.com/logicplanes/kaeso/dev/.github/assets/badges/deploy-to-render-light.svg"></picture></a>
  <a href="https://cloud.digitalocean.com/apps/new?repo=https://github.com/logicplanes/kaeso/tree/prod&refcode=881255e24b11"><picture><source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/logicplanes/kaeso/dev/.github/assets/badges/deploy-to-digitalocean-dark.svg"><img alt="Deploy to DigitalOcean" src="https://raw.githubusercontent.com/logicplanes/kaeso/dev/.github/assets/badges/deploy-to-digitalocean-light.svg"></picture></a>
  <a href="https://console.aws.amazon.com/cloudformation/home#/stacks/create/review?templateURL=https%3A%2F%2Fkaeso-cloudformation.s3.amazonaws.com%2Flatest%2Fquick-server.yaml&stackName=kaeso"><picture><source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/logicplanes/kaeso/dev/.github/assets/badges/launch-on-aws-dark.svg"><img alt="Launch on AWS" src="https://raw.githubusercontent.com/logicplanes/kaeso/dev/.github/assets/badges/launch-on-aws-light.svg"></picture></a>
  <br>
  <a href="https://portal.azure.com/#create/Microsoft.Template/uri/https%3A%2F%2Fraw.githubusercontent.com%2Flogicplanes%2Fkaeso%2Fprod%2Fdeploy%2Fazure%2Fquick-server.json/createUIFormUri/https%3A%2F%2Fraw.githubusercontent.com%2Flogicplanes%2Fkaeso%2Fprod%2Fdeploy%2Fazure%2FcreateUiDefinition.json"><picture><source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/logicplanes/kaeso/dev/.github/assets/badges/deploy-to-azure-dark.svg"><img alt="Deploy to Azure" src="https://raw.githubusercontent.com/logicplanes/kaeso/dev/.github/assets/badges/deploy-to-azure-light.svg"></picture></a>
  <a href="https://shell.cloud.google.com/cloudshell/editor?cloudshell_git_repo=https://github.com/logicplanes/kaeso&cloudshell_git_branch=prod&cloudshell_workspace=deploy/gcp/quick-server"><picture><source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/logicplanes/kaeso/dev/.github/assets/badges/open-in-cloud-shell-dark.svg"><img alt="Open in Google Cloud Shell" src="https://raw.githubusercontent.com/logicplanes/kaeso/dev/.github/assets/badges/open-in-cloud-shell-light.svg"></picture></a>
  <a href="https://docs.kaeso.app/self-hosting/platforms/kubernetes"><picture><source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/logicplanes/kaeso/dev/.github/assets/badges/install-on-kubernetes-dark.svg"><img alt="Install on Kubernetes" src="https://raw.githubusercontent.com/logicplanes/kaeso/dev/.github/assets/badges/install-on-kubernetes-light.svg"></picture></a>
</p>

Also on [Railway](https://docs.kaeso.app/self-hosting/platforms/railway), [Fly.io](https://docs.kaeso.app/self-hosting/platforms/fly), [Coolify](https://docs.kaeso.app/self-hosting/platforms/coolify), [Dokploy](https://docs.kaeso.app/self-hosting/platforms/dokploy) and [CapRover](https://docs.kaeso.app/self-hosting/platforms/caprover), and on your own computer with [`kaeso up`](https://docs.kaeso.app/cli/local).

<sub>The DigitalOcean button carries a referral code; [its guide](https://docs.kaeso.app/self-hosting/platforms/digitalocean) also has the path without one.</sub>

## Command

```sh
curl -fsSL https://kaeso.app/install-cli.sh | sh
```

`kaeso` is one command for every Kaeso you use; it needs no server and no Docker. The line above installs it on macOS and Linux, and so does Homebrew with `brew install logicplanes/tap/kaeso`. On Windows, run this in PowerShell:

```powershell
irm https://kaeso.app/install-cli.ps1 | iex
```

Then `kaeso login kaeso.example.com` signs you in, and [`kaeso setup`](https://docs.kaeso.app/cli/setup) connects Claude Code, Codex, OpenCode and Gemini CLI. [Every download, updating and removing it](https://docs.kaeso.app/cli/install).

## Call

```python
from openai import OpenAI
client = OpenAI(base_url="https://kaeso.example.com/v1", api_key="sk-kso-…")
print(client.responses.create(model="claude-haiku-5-5", input="Hello").output_text)
```

Apps keep their OpenAI, Anthropic, Gemini or ElevenLabs SDK, and Kaeso [translates](https://docs.kaeso.app/concepts/format-translation) for each of the [53 providers](https://docs.kaeso.app/concepts/supported-providers) and your own vLLM, Ollama, LM Studio or llama.cpp.

Models, prices and limits come from [KPMR](https://kpmr.kaeso.app), the Kaeso Provider & Model Registry, which anyone can read without a key or an account.

## Control

<table>
  <tr>
    <td width="50%" valign="top"><a href="https://docs.kaeso.app/concepts/alias-routes"><b>Routes</b></a><br>Fallbacks, retries, weighted splits and key pools</td>
    <td width="50%" valign="top"><a href="https://docs.kaeso.app/console/limits-and-budgets"><b>Budgets</b></a><br>Hard or soft, per organization, project, member or key</td>
  </tr>
  <tr>
    <td width="50%" valign="top"><a href="https://docs.kaeso.app/console/guardrails"><b>Guardrails</b></a><br>Mask secrets and personal data, or ask your own service</td>
    <td width="50%" valign="top"><a href="https://docs.kaeso.app/console/request-logs"><b>Logs</b></a><br>Cost and timing, content only where you allow it</td>
  </tr>
  <tr>
    <td width="50%" valign="top"><a href="https://docs.kaeso.app/console/members-and-roles"><b>Sign-in</b></a><br>Single sign-on, SCIM, roles and audit logs</td>
    <td width="50%" valign="top"><a href="https://docs.kaeso.app/concepts/mcp-portal"><b>MCP portal</b></a><br>Your MCP servers for claude.ai, ChatGPT and any client</td>
  </tr>
  <tr>
    <td width="50%" valign="top"><a href="https://docs.kaeso.app/console/evals"><b>Evals</b></a><br>Versioned prompts, datasets and scores</td>
    <td width="50%" valign="top"><a href="https://kaeso.app/desktop"><b>Apps</b></a><br>Kaeso for Mac, Windows and Linux, and the <a href="https://docs.kaeso.app/cli"><code>kaeso</code> command</a></td>
  </tr>
</table>

## Speed

At full load, Kaeso 0.12.2 is level with Agentgateway 1.8.1: 8,100 and 8,073 requests a second on two CPU cores, with overlapping rounds. Agentgateway and GoModel deliver the first token sooner and need less memory, and Kaeso needs PostgreSQL and Valkey beside it.

<a href="https://kaeso.app/benchmarks">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/logicplanes/kaeso/dev/.github/assets/benchmark-dark.svg">
    <img alt="Requests per second on two cores: Kaeso 0.12.2 8,100; Agentgateway 8,073; Kaeso with request logs on 6,422; GoModel 4,828; Bifrost 2,335; LiteLLM Rust 681; Portkey 676; LiteLLM Python 89" src="https://raw.githubusercontent.com/logicplanes/kaeso/dev/.github/assets/benchmark-light.svg" width="100%">
  </picture>
</a>

<sub>Requests per second of Kaeso 0.12.2 and other gateways on BerriAI's <a href="https://github.com/BerriAI/ai-gateway-bench">ai-gateway-bench</a> with 64 clients, each gateway on two dedicated cores, median of three rounds on 30 December 2026, run by Kaeso's author. <a href="https://kaeso.app/benchmarks/0.12.2">Every gateway's settings, image digests, raw data and how to rerun it</a>. Every release is also measured against the one before it: <a href="https://github.com/logicplanes/kaeso-benchmarks">release benchmarks</a>.</sub>

Kaeso 0.12.2 serves 68% more requests a second than 0.8.0 with request logs off and 51% more with them on. That gain came with 0.10.7: 0.12.2 shows no speed difference from it.

<a href="https://kaeso.app/benchmarks/0.12.2-paired">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/logicplanes/kaeso/dev/.github/assets/versions-dark.svg">
    <img alt="Requests per second on two shared vCPUs, request logs off: Kaeso 0.12.2 7,323; Kaeso 0.10.7 7,203; Kaeso 0.8.0 4,357" src="https://raw.githubusercontent.com/logicplanes/kaeso/dev/.github/assets/versions-light.svg" width="100%">
  </picture>
</a>

<sub>The same benchmark, mean of 20 paired rounds. It ran on another machine, where the load had more CPUs, so its numbers don't compare with the chart above. <a href="https://kaeso.app/benchmarks/0.12.2-paired">The run, with request logs on too</a>.</sub>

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

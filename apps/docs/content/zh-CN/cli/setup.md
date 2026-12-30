---
title: 连接编程工具
nav: 编程工具
description: 用一条命令将 Claude Code、Codex、OpenCode 和 Gemini CLI 指向 Kaeso，每个工具使用专属密钥，并可随时撤销。
order: 2
---

`kaeso setup` 将本机的编程工具连接到 Kaeso 中的一个项目。它会为您登录，为每个工具创建专属密钥，并按工具文档所述的方式写入工具设置。控制台的 **API 密钥**页面在 **连接编程工具** 中显示适用于该项目的命令。

```bash
kaeso setup --instance kaeso.example.com --org org_01jx7n4t2b8k5m3c9q6w0d1f4h --project proj_01jx7n4w8q2c9v5d3h6k1m0r7t
```

## 前提条件

- 本机上的 `kaeso` 命令。它[用一行命令即可安装](install.md)，无需服务器和 Docker。
- 在项目中创建自己密钥和发送请求的权限（`keys.own.create` 和 `api.request`），您为 `kaeso login` 批准的登录也需要这些权限。
- 以下工具之一：Claude Code、Codex、OpenCode 或 Gemini CLI。

## 连接工具

1. 带上实例和项目运行 `kaeso setup`。省略 `--org` 和 `--project` 时，可在终端中从列表里选择；只有一个组织或一个项目时，命令会直接使用它。
2. 如果本机尚未登录，浏览器会打开以便登录。
3. 命令会根据命令或设置文件夹找到本机的工具，找到多个工具时，会在终端中询问要设置哪些（按回车设置全部）。它为每个工具创建密钥，写入其设置，并列出更改的文件。
4. 它以工具自身的格式、按工具获取模型列表的方式，用每个工具的密钥发送一个请求进行检查，并说明该密钥可调用多少个模型，或请求被拒绝的原因。
5. 启动工具。它的请求现在经由 Kaeso 发送。

如只连接部分工具，请指定它们：`kaeso setup claude-code codex`。命令接受 `claude-code`、`codex`、`opencode` 和 `gemini-cli`。`--yes` 不做任何询问：设置找到的所有工具；除非加上 `--chain-status-line`，否则保留您已有的状态栏；有多个组织或项目可选时需要 `--org` 和 `--project`。没有终端或使用 `--json` 时，命令同样不会询问。

再次运行 `kaeso setup` 是安全的。如果某个工具的密钥仍是您在该项目中处于有效状态的密钥、可调用设置中列出的每个模型且仍能响应，就会保留该密钥；如果其设置已包含命令要写入的内容，则不做任何更改，并在该工具的那一行中说明。使用 `--models` 或 `--expires`，密钥已归档、将在一周内过期或被实例拒绝，换了项目，或本机登录的是另一个人时，会创建新密钥并归档旧密钥。实例暂时未响应检查时，不会因此替换密钥。您在 Codex 或 OpenCode 中为同一实例手动添加的提供方会被原地修改，而不会在旁边再添加一个。

如果安装为模型 API 设置了[独立的主机名](../self-hosting/domains-and-tls.md#模型-api-的独立主机名)，命令仍在实例的地址为您登录，并把模型 API 的地址写入工具。它知道两个地址都属于此实例，因此再次运行会切换之前设置的工具，并保留其密钥。如果模型 API 的地址尚未响应，命令不会更改任何工具，并会加以说明。

命令还会指出优先于其写入内容的设置，这些设置会让工具仍然连到别处：您运行命令所在仓库中 Claude Code 的 `.claude/settings.json` 和 `.claude/settings.local.json`、Codex 的 `.codex/config.toml`、OpenCode 的 `opencode.json` 和 `.opencode/`、Gemini CLI 的 `.gemini/settings.json`，以及从该处到您主文件夹之间的任何 `.env`（Gemini CLI 会读取它而不是 `~/.gemini/.env`）；Claude Code 的管理员设置；带有自己 `model_provider` 的 Codex 配置文件；以及您的 shell 导出的变量。原先让工具连到另一个网关的设置，例如另一个 `ANTHROPIC_BASE_URL` 或 Codex 的 `model_provider`，会被替换并列出；`--undo` 会将其恢复。

## 写入的内容

每个密钥以工具和机器命名，例如“Claude Code · ada-mbp”，90 天后过期，可调用您在项目中可用的所有模型。`--expires` 可取 1、7、30 或 90 天、日期或 `never`，`--models` 可将密钥限定为部分模型。在 **API 密钥**页面归档密钥即可切断某个工具。

| 工具 | 文件 | 写入内容 | 密钥保存位置 |
| --- | --- | --- | --- |
| Claude Code | `~/.claude/settings.json` | `env` 中的 `ANTHROPIC_BASE_URL` 和 `CLAUDE_CODE_ENABLE_GATEWAY_MODEL_DISCOVERY`，以及 `apiKeyHelper`、`customHeadersHelper` 和 `statusLine` | 与 `kaeso` 保存登录信息的位置相同 |
| Codex | `~/.codex/config.toml` | `model_provider = "kaeso"`、带 `auth.command` 的服务商 `[model_providers.kaeso]`，以及在您的模型无法通过该密钥调用时改用的 `model` | 与 `kaeso` 保存登录信息的位置相同 |
| OpenCode | `~/.config/opencode/opencode.json` 及其旁边的 `plugin/kaeso-repository.js` | 包含您可用模型的服务商 `kaeso`，以及一个指明您所在仓库的插件 | 仅您可读的文件，通过 `{file:…}` 引用 |
| Gemini CLI | `~/.gemini/.env` 和 `~/.gemini/settings.json` | `GOOGLE_GEMINI_BASE_URL`、`GEMINI_API_KEY` 和 API 密钥登录方式 | `~/.gemini/.env`，仅您可读 |

之后，Claude Code 的 `/model` 选择器会列出该密钥可调用的项目模型。Claude Code 和 Codex 在需要密钥时会调用 `kaeso setup key <tool>`。该命令只把密钥输出给工具，从不输出到终端。工具的其他设置保持不变；Claude Code 或 Codex 原本会改为发送的凭据（例如 Claude Code `env` 中的 `ANTHROPIC_API_KEY`）会被移除。shell 导出的变量优先于这些文件，因此命令会指出它找到的此类变量，例如 `ANTHROPIC_API_KEY` 或 `GEMINI_API_KEY`；请将其从 shell 配置文件中删除。Gemini CLI 还会先读取其启动目录中的 `.env`，再读取 `~/.gemini/.env`。

`CLAUDE_CONFIG_DIR`、`CODEX_HOME`、`XDG_CONFIG_HOME` 和 `GEMINI_CLI_HOME` 会像对工具一样改变这些文件的位置。在 Windows 上，`~` 指您的用户文件夹。

命令只修改它设置的项：注释、设置的顺序、缩进、换行符和字节顺序标记都保持原样，带注释的 `opencode.jsonc` 和 Gemini CLI 的 `settings.json` 也是如此。如果存在 OpenCode 的 `opencode.jsonc`，设置会写入该文件，因为 OpenCode 在 `opencode.json` 之后读取它。链接到其他位置的设置文件仍保持为链接，修改写入其指向的文件。

`--dry-run` 只显示命令将添加、移除或替换的设置，从不显示文件中的其他设置，也不创建密钥。加上 `--json` 时，它会为应用或脚本列出每个工具的文件：`shown`（路径）、`creates`，以及 `sets`，即它添加的设置（密钥文件为 `null`）；`takes_out` 列出它移除的设置，`replaces` 列出原先让工具指向别处的设置及其原值。项目设有花费预算时，Codex 的网页搜索需要限制搜索次数；`--no-web-search` 会在 Codex 设置中关闭它。

## 工具设置无法修改时

每个工具单独设置：一个工具的设置出现问题，绝不会妨碍其他工具。命令会让这样的文件保持原样，不为该工具创建密钥，并说明问题是什么、在哪里：

```text
✗ OpenCode 未设置：~/.config/opencode/opencode.json 将 provider.kaeso 设为了对象以外的内容（第 3 行，第 16 列），kaeso 不会修改它。
  请在该处修正后重新运行命令。
```

以下情况下命令不会修改文件：文件不是有效的 JSON 或 TOML、不是 UTF-8 文本、命令要修改的设置类型与工具文档不符、该设置出现两次、文件大于 4 MB、文件为只读、文件是文件夹、文件链接到不存在的文件，或者其路径上的某个文件夹实际是文件。一个工具的文件要么全部写入，要么全部不写：某次写入失败时，之前已写入的文件会恢复原内容。

当命令处理的每个工具都已设置好时，`kaeso setup` 以 `0` 退出。若有一个或多个工具无法设置，它仍会设置其他工具，并以这些失败对应的[退出码](reference.md#退出码)退出；失败原因不同时以 `1` 退出。加上 `--json` 时，标准输出仍会列出每个工具，每个都带有 `outcome`：`set_up`；未做更改时为 `unchanged`；使用 `--dry-run` 时为 `planned`；`skipped` 并附 `reason`（`not_found`、`not_chosen`、`stopped`，或使用 `--repo` 时为 `no_repository_settings`）；或 `failed` 并附 `error`，其中给出 `file`、`line` 和 `column`。`--undo` 对每个工具也是如此，`outcome` 为 `undone`、`failed`，按 Ctrl+C 后则为 `skipped`。

按 Ctrl+C 会以退出码 `11` 停止，且不会留下无用的密钥：正在创建、替换或撤销的密钥会先归档，已处理好的工具保持不变，输出会列出尚未处理的工具。再按一次 Ctrl+C 会立即停止；此时会指出可能留下的密钥以及将其归档的命令。

## Claude Code 状态栏中的预算

Claude Code 会在提示符下方显示 Kaeso 预算，例如 `Kaeso · 今日 $50 已用 78% · 00:00 重置`：即计入该工具密钥的预算（密钥自身的、您的、项目的，或在您有权查看组织限额时计入该项目的组织预算）中最接近用完的那个。对于[组的限额](../console/groups.md#限制)，它计入您所在的组中由成员共享的限额；每个成员各自享有的限额不报告可显示的用量；如果您无权查看组织的成员，则不计入任何组的限额。用量达到 75% 时该行变为黄色，达到 95% 时变为红色；没有适用的预算或无法连接实例时不显示任何内容。它需要有查看项目限额的权限。

Claude Code 为此运行 `kaeso setup status --line claude-code`，该命令最多每 30 秒询问一次实例。您已有的状态栏会保留：在终端中，命令会询问是否在其后显示 Kaeso 的部分，`--chain-status-line` 则直接这样做。`--no-status-line` 不添加状态栏。`kaeso setup status` 会列出本机已设置的每个工具的预算。

## 仓库和分支

Claude Code 和 OpenCode 还会把它们所在的仓库和分支告诉 Kaeso，这样[请求日志](../console/request-logs.md)就能显示每个请求是为哪项工作发出的。两者都会运行 `kaeso setup headers`：该命令读取 Git 检出，输出其 `origin` 远程仓库的地址（不含用户名、密码或令牌）以及分支；在检出之外它不输出任何请求头，工具的请求照常通过。含有请求头无法承载的字符的分支或地址会被省略。

- Claude Code 通过 `customHeadersHelper` 每五分钟运行一次该命令，因此分支会跟上 `git checkout`。Claude Code 只从您自己的设置和管理员设置中读取此项；如果您已为其他网关设置了 helper，它会保持不变。
- OpenCode 1 会加载其设置旁边的插件，该插件最多每分钟运行一次该命令，并且只为发往 `kaeso` 服务商的请求添加这些请求头。OpenCode 2 不会加载它。
- Codex 会自行指明仓库。Gemini CLI 两者都不发送。

## 仓库设置

`--repo` 写入当前所在仓库的设置，而不是您个人的设置：`.claude/settings.local.json`、`.codex/config.toml` 和 `opencode.json`。Gemini CLI 没有仓库级设置。仓库的设置会获得自己的密钥，与您的其他密钥保存在同一位置，绝不会替换您个人设置的密钥。命令会指出它写入但 git 未忽略的每个文件：这些文件包含您机器上的路径，提交前请将其加入 `.gitignore`。

## 适用于本机所有账户的设置

`--managed` 写入 Claude Code 的管理员设置，本机所有账户都会读取且无法更改。请以管理员身份运行，例如使用 `sudo`：

```bash
sudo kaeso setup --managed --instance kaeso.example.com
```

该文件在 macOS 上为 `/Library/Application Support/ClaudeCode/managed-settings.json`，在 Linux 上为 `/etc/claude-code/managed-settings.json`，在 Windows 上为 `C:\Program Files\ClaudeCode\managed-settings.json`。它按地址指定实例；命令为此无需登录，也不创建密钥。它会向实例询问其模型 API 的地址；实例没有响应时，它写入实例自己的地址并加以说明。之后每个人运行一次 `kaeso setup claude-code`，获取自己的密钥。

## 撤销

```bash
kaeso setup --undo
```

`--undo` 将每个文件逐字节恢复到首次设置之前的状态，并归档工具的密钥。归档需要 kaeso 的登录具有 `account.keys.manage`（**完全访问**包含此权限）；没有该权限时，`--undo` 会列出每个密钥，由您在控制台中归档。指定工具可只撤销这些工具。设置之后被修改过的文件保持不变；`--force` 会强制恢复。加 `--repo` 或 `--managed` 可撤销相应设置。再次运行 `kaeso setup` 时，在其写入之后您修改过的文件也会保持不变，除非加上 `--force`。

命令将备份保存在您的[实例列表](instance-list.md)旁边的 `setup` 中。

## 后续步骤

- [API 密钥](../console/api-keys.md)：查看、停用和归档工具的密钥。
- [限额和预算](../console/limits-and-budgets.md)：为项目或您的密钥设置预算。
- [命令](reference.md)：`kaeso setup` 的全部选项。

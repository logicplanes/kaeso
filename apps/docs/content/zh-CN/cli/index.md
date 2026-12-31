---
title: Kaeso CLI
nav: 概览
description: 用一个命令 kaeso 管理您使用的所有 Kaeso 实例，无论您是在终端前操作，还是作为智能体调用。
order: 3
---

`kaeso` 是一个用于您所有 Kaeso 实例的命令。您只需添加一次实例，通过浏览器登录每个实例，然后就能对任一实例运行命令。它可在 macOS、Linux 和 Windows 上运行。

```bash
kaeso login kaeso.example.com
kaeso project list
```

## 开始之前

- 一个 Kaeso 实例的地址，例如 `kaeso.example.com`，以及该实例上的账户。

## 安装命令

在您自己的电脑上运行适用于您系统的那一行。它只安装命令本身，不需要服务器，也不需要 Docker：

```bash tab="macOS 和 Linux"
curl -fsSL https://kaeso.app/install-cli.sh | sh
```

```powershell tab="Windows"
irm https://kaeso.app/install-cli.ps1 | iex
```

```bash tab="Homebrew"
brew install logicplanes/tap/kaeso
```

之后 `kaeso --version` 会输出 `kaeso {{version}}`。[安装和更新 CLI](install.md)列出了所有下载文件、Linux 软件包、`kaeso upgrade` 以及移除命令的方法。

## 登录实例

1. 带上实例地址运行 `kaeso login`：

   ```bash
   kaeso login kaeso.example.com
   ```

2. 浏览器会打开实例的授权页面。如果控制台要求，请先在那里登录。
3. 选择该命令可以做什么，然后选择**授权**。
4. 终端输出 `已以 … 的身份登录 Example (kaeso.example.com)`。

![终端中运行 kaeso login kaeso.example.com：命令输出它在浏览器中打开的地址，等待确认，然后输出已以 Ada Okafor 的身份登录 Example](images/cli-sign-in.webp "一次完整的登录。那段长地址就是命令在浏览器中打开的地址。")

该命令会检查 Kaeso 是否在该地址响应，把实例添加到您的列表，并将其设为当前实例。登录信息保存在操作系统的凭据存储中（[登录信息保存在哪里](instance-list.md#登录信息保存在哪里)）。

这次登录是您账户下名为 Kaeso CLI 的智能体。它能做的永远不会超过您本人，您可以在控制台的**设置** › **账户** › **智能体**中撤销它（[智能体](../api/mcp.md)）。

您可以在**设置** › **账户** › **智能体**中复制此实例的登录命令。CLI 直接调用平台 API。它的条目不显示模型，命令也不会出现在 MCP 工具调用列表中。

### 不用浏览器登录

在服务器上、容器中或通过 SSH 时，请改用验证码登录：

```bash
kaeso login kaeso.example.com --device
```

该命令会输出一个验证码（例如 `BCDF-GHJK`）和地址 `https://kaeso.example.com/device`。在任意设备上打开该地址，登录，输入验证码并授权。验证码的有效期为 15 分钟。

> [!WARNING]
> 只有在您亲自发起登录时才输入验证码。别人给您的验证码会让对方的机器登录到您的账户。

## 使用多个实例

添加更多实例，然后在它们之间切换，或者为单条命令指定一个实例：

```bash
kaeso instance add staging.kaeso.example.com --name Staging
kaeso instance list
kaeso instance use Staging
kaeso whoami --instance kaeso.example.com
```

`kaeso instance list` 用 `*` 标记当前实例。`--instance` 和 `KAESO_INSTANCE` 接受实例的名称、地址或 ID，适用于所有命令。

![终端中运行 kaeso instance list，用星号标记实例 Example，随后 kaeso whoami 输出账户、实例和组织](images/cli-instance-list.webp "星号标记当前实例；kaeso whoami 显示您在该实例上的身份。")

## 运行命令

针对实例资源的命令写法处处相同：先是资源，然后是要做的事。

```bash
kaeso org list
kaeso project list --org Northwind
```

`--org` 接受组织的名称或 ID。如果您只属于一个组织，可以省略它。

![终端中运行 kaeso project list，按列输出五个项目：名称、创建日期和 ID](images/cli-project-list.webp "kaeso project list：每个项目一行，并带有其他命令使用的 ID。")

## 在脚本和智能体中使用

在任意命令后加上 `--json`。结果会是标准输出上的一个 JSON 文档，命令也绝不会提问：

```bash
kaeso project list --json
```

失败的命令会在标准错误上以 JSON 输出错误。它的退出码说明问题所在，例如需要登录时为 `4`（[退出码](reference.md#退出码)）。

在 CI 中，通过 `KAESO_TOKEN` 提供访问令牌，通过 `KAESO_INSTANCE` 指定实例。这样命令既不使用凭据存储，也不使用浏览器。

### 让编程智能体使用它

能在您的计算机上运行命令的智能体（例如 Claude Code 或 Codex），在您登录后即可使用 `kaeso`。例如，您可以这样要求它：“用 kaeso 命令显示昨天每个模型的费用”：

```bash
kaeso usage show --by model --from yesterday --to yesterday --json
```

- **它拥有您登录时授予该命令的权限。** 如果智能体只应读取数据，请在授权页面上选择较少的权限。
- **没有 `--yes` 就不会删除或归档任何内容：** 智能体使用 `--json` 时，命令会失败并返回退出码 `2`。
- **请自行创建密钥。** `kaeso key create` 会输出新密钥，而它会留在智能体的对话中。

使用 [MCP 服务器](../api/mcp.md)时，智能体有自己的登录和自己的权限，缺少权限时会向您申请。

## 后续步骤

- [安装和更新 CLI](install.md)：下载适用于您系统的命令、更新或移除它，并设置补全和手册。
- [在本机运行 Kaeso](local.md)：用 `kaeso up` 和 Docker 安装并启动自己的 Kaeso。
- [命令](reference.md)：查阅每个命令、选项、环境变量和退出码。
- [实例列表和登录信息](instance-list.md)：了解列表和登录信息保存在哪里，以及列表的文件格式。

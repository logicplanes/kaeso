---
title: 安装和更新 CLI
nav: 安装和更新
description: 在 macOS、Linux 或 Windows 上只安装 kaeso 命令，无需服务器和 Docker，并了解如何更新和移除它。
order: 1
---

用一行命令在您的电脑上安装 `kaeso`。这里安装的只是命令本身，用于已在某处运行的 Kaeso：它不需要服务器，也不需要 Docker。要搭建 Kaeso 服务器，请改为按照[快速开始](../get-started/quick-start.md)操作。

```bash tab="macOS 和 Linux"
curl -fsSL https://kaeso.app/install-cli.sh | sh
```

```powershell tab="Windows"
irm https://kaeso.app/install-cli.ps1 | iex
```

```bash tab="Homebrew"
brew install logicplanes/tap/kaeso
```

然后用 `kaeso login` 加上您的 Kaeso 地址登录（[登录实例](index.md#登录实例)）。

## 使用安装程序安装

1. 运行本页开头适用于您系统的命令。在 Windows 上，请在 PowerShell 中运行。
2. 安装程序最后输出 `kaeso {{version}} is installed at` 和路径。在 macOS 和 Linux 上是 `~/.local/bin/kaeso`，在 Windows 上是 `%LOCALAPPDATA%\Programs\Kaeso\bin\kaeso.exe`。
3. 在 macOS 和 Linux 上，如果安装程序提示该文件夹不在 `PATH` 中，请用它输出的那一行将其加入。在 Windows 上，安装程序会自动添加；请打开一个新终端。
4. 运行 `kaeso version`。它会输出 `kaeso {{version}}` 以及该命令的构建信息。

安装程序会选择适用于您系统和处理器的下载文件，并将其 SHA-256 与发布版本的 `kaeso-checksums.txt` 比对。两者不一致或下载的命令无法启动时，它不会安装任何内容。

要安装到其他文件夹或安装较早的版本，请向安装程序传入选项：

```bash tab="macOS 和 Linux"
curl -fsSL https://kaeso.app/install-cli.sh | sh -s -- --dir /usr/local/bin --version {{version}}
```

```powershell tab="Windows"
$env:KAESO_CLI_DIR = "C:\Tools"
$env:KAESO_CLI_VERSION = "{{version}}"
irm https://kaeso.app/install-cli.ps1 | iex
```

在 Linux 上，`--static` 会安装静态构建，无论系统的 glibc 是哪个版本。

在只能访问 GitHub 的服务器上，请从发布版本运行同一个安装程序：

```bash tab="macOS 和 Linux"
curl -fsSL https://github.com/logicplanes/kaeso/releases/latest/download/install-cli.sh | sh
```

```powershell tab="Windows"
irm https://github.com/logicplanes/kaeso/releases/latest/download/install-cli.ps1 | iex
```

## 使用 Homebrew 安装

在 macOS 和 Linux 上，[Homebrew](https://brew.sh) 从 Kaeso 的 tap 安装该命令，其中包含每个稳定版本：

```bash
brew install logicplanes/tap/kaeso
```

它还会安装手册页以及 bash、zsh 和 fish 的补全脚本。`brew upgrade kaeso` 用于更新该命令。

## 下载

每个发布版本都在[其 GitHub 页面](https://github.com/logicplanes/kaeso/releases/latest)的资源中提供这些文件。以下是 Kaeso {{version}} 的链接。

| 系统 | 处理器 | 下载 |
| --- | --- | --- |
| macOS | Apple 芯片 | [kaeso-{{version}}-aarch64-apple-darwin.tar.gz](https://github.com/logicplanes/kaeso/releases/download/v{{version}}/kaeso-{{version}}-aarch64-apple-darwin.tar.gz) |
| macOS | Intel | [kaeso-{{version}}-x86_64-apple-darwin.tar.gz](https://github.com/logicplanes/kaeso/releases/download/v{{version}}/kaeso-{{version}}-x86_64-apple-darwin.tar.gz) |
| Linux | x86_64 | [kaeso-{{version}}-x86_64-unknown-linux-gnu.tar.gz](https://github.com/logicplanes/kaeso/releases/download/v{{version}}/kaeso-{{version}}-x86_64-unknown-linux-gnu.tar.gz) |
| Linux | ARM64 | [kaeso-{{version}}-aarch64-unknown-linux-gnu.tar.gz](https://github.com/logicplanes/kaeso/releases/download/v{{version}}/kaeso-{{version}}-aarch64-unknown-linux-gnu.tar.gz) |
| Linux（静态） | x86_64 | [kaeso-{{version}}-x86_64-unknown-linux-musl.tar.gz](https://github.com/logicplanes/kaeso/releases/download/v{{version}}/kaeso-{{version}}-x86_64-unknown-linux-musl.tar.gz) |
| Linux（静态） | ARM64 | [kaeso-{{version}}-aarch64-unknown-linux-musl.tar.gz](https://github.com/logicplanes/kaeso/releases/download/v{{version}}/kaeso-{{version}}-aarch64-unknown-linux-musl.tar.gz) |
| Windows | x86_64 | [kaeso-{{version}}-x86_64-pc-windows-msvc.zip](https://github.com/logicplanes/kaeso/releases/download/v{{version}}/kaeso-{{version}}-x86_64-pc-windows-msvc.zip) |
| Windows | ARM64 | [kaeso-{{version}}-aarch64-pc-windows-msvc.zip](https://github.com/logicplanes/kaeso/releases/download/v{{version}}/kaeso-{{version}}-aarch64-pc-windows-msvc.zip) |

Linux 下载文件需要 glibc 2.35 或更高版本，例如 Ubuntu 22.04 和 Debian 12 所带的版本。静态版本不依赖系统的任何库，可在所有发行版上运行，包括 Alpine；glibc 较旧时，安装程序会选择静态版本。

每个压缩包解压后是一个文件夹，其中有 `kaeso`、`completions` 中五种 shell 的补全脚本、`man` 中的手册页以及许可证。

### 手动安装下载文件

1. 将适用于您系统的压缩包和 `kaeso-checksums.txt` 下载到同一个文件夹。
2. 校验压缩包。命令会输出压缩包的名称和 `OK`：

   ```bash tab="Linux"
   sha256sum --check --ignore-missing kaeso-checksums.txt
   ```

   ```bash tab="macOS"
   shasum -a 256 --check --ignore-missing kaeso-checksums.txt
   ```

   ```powershell tab="Windows"
   (Get-FileHash kaeso-{{version}}-x86_64-pc-windows-msvc.zip).Hash.ToLower()
   Select-String x86_64-pc-windows-msvc kaeso-checksums.txt
   ```

   在 Windows 上，这两条命令输出相同的哈希值。

3. 解压压缩包，并将 `kaeso` 移动到 `PATH` 中的某个文件夹。

要确认下载文件是在哪里构建的，请用 GitHub CLI 验证其证明。证明中会给出 Release 工作流和提交：

```bash
gh attestation verify kaeso-{{version}}-x86_64-unknown-linux-gnu.tar.gz --repo logicplanes/kaeso
```

### 适用于 Debian、Ubuntu、Fedora 和 RHEL 的软件包

发布版本还提供 `kaeso-cli-{{version}}-linux-x86_64.deb` 和 `.rpm`，以及两者的 `aarch64` 版本。它们包含静态构建，并安装 `/usr/bin/kaeso`、手册页以及 bash、zsh 和 fish 的补全脚本。

```bash tab="Debian 和 Ubuntu"
sudo apt install ./kaeso-cli-{{version}}-linux-x86_64.deb
```

```bash tab="Fedora 和 RHEL"
sudo dnf install ./kaeso-cli-{{version}}-linux-x86_64.rpm
```

### 从源代码构建

借助 [rustup](https://rustup.rs)，从 Kaeso 的代码仓库构建该命令，并安装到 Cargo 的 `bin` 文件夹：

```bash
git clone --depth 1 --branch v{{version}} \
  https://github.com/logicplanes/kaeso.git
cargo install --locked --path kaeso/crates/kaeso-cli
```

## 更新命令

`kaeso upgrade` 会用最新版本覆盖您正在运行的命令：

```bash
kaeso upgrade
```

它会输出变更，例如 `kaeso 1.4.0 已更新为 1.5.0。`，或 `已安装 kaeso {{version}}。`。

该命令会下载发布版本中适用于您系统的压缩包，对照 `kaeso-checksums.txt` 校验其 SHA-256，并在替换旧命令之前先启动一次新命令。升级失败或中断时，旧命令保持不变。在 Windows 上，如果某个文件被其他程序短暂占用（例如病毒扫描程序正在检查新命令），会在约两秒内重试。如果一直被占用，错误信息会指出该文件。

- `kaeso upgrade --check` 仅检查是否有新版本。
- `kaeso upgrade --to {{version}}` 安装指定的版本，也可以是较早的版本。

`kaeso upgrade` 只更新 `kaeso` 命令本身。实例由其自身或其安装方式更新（[升级](../self-hosting/upgrades.md)）。

> [!NOTE]
> 如果 `kaeso` 是通过软件包安装的，即 `.deb`、`.rpm`、Homebrew 或其他软件包管理器，`kaeso upgrade` 不会改动该命令，并会说明如何更新该软件包。

在无法访问 GitHub 的服务器上，请将 `KAESO_DOWNLOAD_URL` 设为发布版本的一份副本，安装程序和 `kaeso upgrade` 随后会从那里下载。该副本需通过 HTTPS 提供与 `https://github.com/logicplanes/kaeso/releases` 相同的路径。

## 阅读手册和补全命令

`kaeso man` 输出手册页，压缩包和 Linux 软件包中每个命令各有一页。要用 `man` 阅读，请把它们写入 `MANPATH` 中的某个文件夹：

```bash
kaeso man --dir ~/.local/share/man/man1
man kaeso-upgrade
```

`kaeso completions` 输出 `bash`、`zsh`、`fish`、`powershell` 或 `elvish` 的补全脚本；压缩包的 `completions` 文件夹中也有同样的脚本。对于 zsh，请把它写入 `fpath` 中的某个文件夹，这里是 `~/.zshrc` 在调用 `compinit` 之前用 `fpath=(~/.zfunc $fpath)` 添加的文件夹：

```bash
mkdir -p ~/.zfunc
kaeso completions zsh > ~/.zfunc/_kaeso
```

## 移除命令

请先撤销该命令所做的设置，因为 Claude Code 和 Codex 会向它获取密钥：

1. 恢复编程工具的设置，并归档它们的密钥（[撤销设置](setup.md#撤销)）：

   ```bash
   kaeso setup --undo
   ```

2. 如果不再需要用 `kaeso up` 在本机运行的 Kaeso，请先将其删除，因为这需要用到该命令（[删除安装](local.md#删除安装)）。

3. 退出每个实例，并将其从列表中移除。`kaeso instance list` 会显示它们的名称：

   ```bash
   kaeso instance remove Example
   ```

4. 按安装时的方式移除命令。第一行适用于在 macOS 和 Linux 上使用安装程序的情况：

   ```bash tab="macOS 和 Linux"
   rm ~/.local/bin/kaeso
   ```

   ```powershell tab="Windows"
   Remove-Item -Recurse "$env:LOCALAPPDATA\Programs\Kaeso\bin"
   ```

   ```bash tab="Homebrew"
   brew uninstall kaeso
   ```

   ```bash tab="Debian 和 Ubuntu"
   sudo apt remove kaeso-cli
   ```

   ```bash tab="Fedora 和 RHEL"
   sudo dnf remove kaeso-cli
   ```

   在 Windows 上，安装程序还将该文件夹加入了您的 `Path`。请在**编辑帐户的环境变量**中将其移除。如果您安装到了其他文件夹，请删除那里的 `kaeso`。

保留下来的是 Kaeso 的设置文件夹，其中有您的实例列表（[列表的位置](instance-list.md#列表在哪里)）。您没有结束的登录信息会留在系统的凭据存储中，名称为 `app.kaeso.cli`。

> [!WARNING]
> 只有在没有其他程序使用时，才删除该设置文件夹。适用于 Windows 和 Linux 的 Kaeso 应用读取同一份列表，用 `kaeso up` 创建的安装也将密码和 `master-keys` 存放在那里。

## 出现问题时

### `kaeso: command not found`

安装程序写入的文件夹不在您的 `PATH` 中。请将安装程序输出的那一行加入 shell 的启动文件，例如 `~/.zshrc` 或 `~/.bashrc`，然后打开一个新终端。

### 安装程序提示压缩包与发布版本列出的不一致

下载在传输途中损坏，或者您与 GitHub 之间的某个环节改动了它。请重新运行安装程序。如果问题仍然存在，请换一个网络下载并报告此问题。

### `kaeso upgrade` 提示您无权写入文件夹

该命令位于您的账户无权写入的文件夹中，例如 `/usr/local/bin`。请运行 `sudo kaeso upgrade`，在 Windows 上请在以管理员身份启动的终端中运行 `kaeso upgrade`，或者用安装程序安装到您的主文件夹。

## 后续步骤

- [Kaeso CLI](index.md)：登录一个实例并运行您的第一批命令。
- [命令](reference.md)：查阅 `kaeso upgrade`、`kaeso version` 以及其他所有命令。

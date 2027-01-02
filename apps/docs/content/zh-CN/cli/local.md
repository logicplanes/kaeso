---
title: 在本机运行 Kaeso
nav: 本地安装
description: 用 kaeso up 和 Docker 在自己的机器上安装、启动、更新和删除 Kaeso，可同时运行多个。
order: 1
---

`kaeso up` 在您的机器上安装 Kaeso，并在 Docker 中启动它。一条命令就能得到一个运行中的实例，用来试用 Kaeso 或针对它开发，之后由 `kaeso` 管理。

```bash
kaeso up
```

如果是供他人通过域名访问的服务器，请改用[安装脚本](../self-hosting/installation.md)。[Mac 版](../console/desktop-app.md#在此-mac-上设置-kaeso)以及 [Windows 和 Linux 版](../console/desktop-app-windows-linux.md#在此电脑上运行-kaeso) Kaeso 应用无需终端即可完成同样的操作，也会显示您在此创建的安装。

## 开始之前

- `kaeso` 命令（[安装命令](index.md#安装命令)）。
- Docker，Compose 版本为 2.24 或更高：macOS 上用 Docker Desktop、OrbStack 或 Colima，Windows 上用 Docker Desktop，Linux 上用 Docker Engine 28 或更高版本，或 Docker Desktop。更旧的 Docker Engine 会让同一网络中的其他机器访问该安装。
- 供 Docker 使用的 4 GB 内存和 5 GB 可用磁盘，64 位 Intel、AMD 或 Arm 机器。

## 检查 Docker

```bash
kaeso local check
```

该命令说明本机有哪个 Docker、Kaeso 能否在其中运行，以及不能运行时该怎么做。它不会启动或更改任何内容。

## 启动 Kaeso

1. 运行 `kaeso up`。如果 Docker 未运行，命令会启动它：优先启动 Docker 上下文所指的那个，否则启动找到的那个。在 Linux 上，系统可能会要求输入密码。首次运行随后会下载 Kaeso 的镜像，需要几分钟。在终端中可以看到下载了多少。如果启动耗时较长，命令会说明正在等待什么（例如数据库或网关）以及启动已用多长时间。
2. 命令输出 `Kaeso“local”正在运行，地址为 http://localhost:8080。`，并在浏览器中打开设置链接。
3. 在打开的页面上创建第一个用户。

该安装名为 `local`，现在是[实例列表](instance-list.md)中的当前实例。它只在本机响应，使用从 8080 起第一个空闲的端口；`--port` 可指定其他端口。`--no-open` 只输出设置链接而不打开。

本地安装不发送邮件。因此邀请或登录链接不会送达任何人，也不会出现在其他地方。要发送邮件，请在安装文件夹的 `.env` 中[添加 SMTP 服务器](../self-hosting/email.md#设置-smtp)。

## 停止和启动

```bash
kaeso down
kaeso up
kaeso restart gateway
```

`kaeso down` 停止安装并保留数据，`kaeso up` 再次启动它。`kaeso restart` 重启所有服务，或只重启指定的服务。

## 查看运行情况

`kaeso status` 显示安装是否在运行、它的地址、版本和文件夹，以及每个服务的状态：

```bash
kaeso status
kaeso logs gateway --follow
```

`kaeso logs` 输出所有服务或指定服务的最后 100 行。加上 `--follow` 会持续输出新行，直到您按 Ctrl+C。`kaeso down` 会删除容器及其日志，此后该命令会提示安装未在运行。

## 运行多个安装

给 `kaeso up` 一个名称，即可在第一个旁边再安装一个 Kaeso。每个安装都有自己的端口、数据和实例列表条目：

```bash
kaeso up work --port 9000
kaeso local list
kaeso status --instance work
```

名称由 1 到 32 个小写字母、数字和连字符组成。其他命令作用于 `--instance` 指定的安装，否则作用于当前实例对应的安装，或唯一的安装。

## 访问您电脑上的服务器

新安装无法访问您电脑上的服务器，例如 LM Studio 或 Ollama。首次启动时，`kaeso up` 会在终端中询问是否允许；不作回答、没有终端或使用 `--json` 时保持关闭。`--local-servers` 表示预先同意。已有的安装可以这样更改：

```bash
kaeso local servers on
```

然后以 `host.docker.internal` 作为主机输入，例如 LM Studio 为 `http://host.docker.internal:1234`。`kaeso local servers off` 取消访问。如果安装正在运行，两者都会重启网关。

该访问适用于此安装的自定义服务商和 MCP 服务器。其管理员届时可以访问您电脑上的所有服务器，包括仅监听 `127.0.0.1` 的服务器；在使用 Docker Engine 的 Linux 上，后者仍无法访问。Kaeso 只允许这台电脑的那一个地址。Docker 可能会更改该地址，因此 `kaeso up`、`restart` 和 `update` 每次都会重新查询。如果您自己修改过该安装的 `compose.override.yaml`，命令不会改动它，而是输出需要添加的内容。

### Rootless Docker

Linux 上的 [rootless Docker](https://docs.docker.com/engine/security/rootless/) 把容器放在它自己的网络中，它为您的电脑给出的地址会指回该网络。命令会先尝试该地址。如果没有响应，`kaeso local servers on` 会说明这一点且不作任何更改，`kaeso up --local-servers` 则会在没有该访问的情况下继续。

Docker 自身的两项设置可以打通这条路：

1. 查看此 Docker 使用哪个网络驱动。`docker version` 在 `rootlesskit` 下以 `NetworkDriver` 给出。每个驱动用各自的地址代表您的电脑：

   | `NetworkDriver` | 地址 |
   | --- | --- |
   | `gvisor-tap-vsock` | `10.0.2.1` |
   | `slirp4netns`、`pasta` | `10.0.2.2` |

   在 `~/.config/docker/daemon.json` 中写明该地址：

   ```json
   { "host-gateway-ips": ["10.0.2.1"] }
   ```

2. 让该地址通向您的电脑。运行 `systemctl --user edit docker` 并添加：

   ```ini
   [Service]
   Environment="DOCKERD_ROOTLESS_ROOTLESSKIT_DISABLE_HOST_LOOPBACK=false"
   ```

3. 重启 Docker，然后再次允许访问：

   ```bash
   systemctl --user restart docker
   kaeso local servers on
   ```

> [!WARNING]
> 使用这些设置后，此 Docker 的每个容器（不仅是 Kaeso 的容器）都可以访问您电脑上的所有服务器，包括仅监听 `127.0.0.1` 的服务器。Docker 默认关闭这条路。

## 更新

```bash
kaeso update
```

该命令把安装更新到最新稳定版，或 `--version` 指定的版本，然后重启。它会对照清单校验版本，并在更改之前让新版本检查您的设置。如果版本说明列出了手动步骤，命令会先询问；`--yes` 代您确认。

在使用 Docker Engine 的 Linux 上，新安装还会运行 Kaeso 的[更新器](../self-hosting/upgrades.md#更新器)，实例管理员可以在控制台中更新。`kaeso up --no-updater` 不启用它。

没有更新器的安装（例如在 Mac 或 Windows 上）可在 [Kaeso 应用](../console/desktop-app.md#管理此-mac-上的-kaeso)内的控制台中更新：在**设置** › **实例** › **更新**下点击**立即更新**，应用会安装最新版本。在浏览器中，该页面会显示 `kaeso update`。

更新器正在安装版本时，`kaeso update`、`up`、`down`、`restart`、`local servers` 和 `local remove` 会等待其完成并显示进度。如果更新器安装的正是您要的版本，`kaeso update` 就无需再做任何事。这些命令执行期间更新器保持停止。命令结束后（包括出错或按下 Ctrl+C 时）更新器恢复运行，除非该命令停止或删除了安装。

## 运行安装中的 Kaeso 命令

`kaeso admin` 运行安装中 `kaeso-instance` 程序的命令，例如生成新的设置链接或移除用户的双重验证（[运行 Kaeso 的命令](../self-hosting/installation.md#运行-kaeso-的命令)）：

```bash
kaeso admin setup-link
kaeso admin user reset-2fa owner@example.com
```

`kaeso admin help` 列出这些命令。`kaeso` 自身的选项（如 `--instance`）须写在 `admin` 之前。

## 删除安装

```bash
kaeso local remove work
```

> [!WARNING]
> 这会永久删除该安装的用户、密钥、设置和请求日志。没有命令能恢复它们。

在终端中，命令会要求您输入安装的名称。使用 `--json` 或没有终端时，只有加上 `--yes` 才会删除。该安装也会从实例列表中移除。

## 出现问题时

| 命令提示 | 处理方法 |
| --- | --- |
| 未安装 Docker | 安装 Docker Desktop 或 Docker Engine |
| Docker 未运行 | 启动 Docker Desktop 或 Docker 服务。`kaeso up` 未能启动它 |
| 数据在另一个 Docker 中 | 启动当初安装它的 Docker，或用 `docker context use` 选择它 |
| Docker 已启动但没有响应 | 查看 Docker Desktop 是否需要您操作，例如接受其条款 |
| 端口被占用 | 用 `--port` 指定其他端口，或停止占用它的程序 |
| Docker 的磁盘已满 | 用 `docker system prune` 释放空间，或扩大 Docker Desktop 的磁盘 |
| 安装未能启动 | 查看 `kaeso logs`，排除原因后再次运行 `kaeso up` |
| 缺少某个服务，或更新留下了容器 | 运行 `kaeso up`。该命令会清理这些容器、保留数据并启动缺少的服务 |
| 某个服务状态异常 | 用 `kaeso logs <服务>` 查看其日志，排除原因后运行 `kaeso restart <服务>` |

## 后续步骤

- [命令](reference.md#本地安装)：查阅本地安装各命令的每个选项。
- [实例列表和登录信息](instance-list.md#本地安装)：了解本地安装的文件保存在哪里。
- [Kaeso CLI](index.md#登录实例)：登录该安装，以便在终端中管理它。

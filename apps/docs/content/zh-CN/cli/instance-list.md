---
title: 实例列表和登录信息
nav: 实例列表
description: kaeso 在 macOS、Linux 和 Windows 上把实例和登录信息保存在哪里，以及实例列表的文件格式。
order: 3
---

`kaeso` 在您的机器上保存两样东西：实例列表，存放在一个 JSON 文件中；登录信息，存放在操作系统的凭据存储中。该文件从不包含令牌，因此您可以阅读、复制和备份它。

```json
{
  "version": 1,
  "current": "01a2517e-5512-724f-8397-aa2b6f7d8076",
  "instances": [
    {
      "id": "01a2517e-5512-724f-8397-aa2b6f7d8076",
      "name": "Example",
      "url": "https://kaeso.example.com",
      "added_at": "2026-12-07T10:00:00Z",
      "last_opened_at": null
    }
  ]
}
```

## 列表在哪里

该文件是 Kaeso 设置文件夹中的 `instances.json`：

| 系统 | 文件夹 |
| --- | --- |
| macOS | `~/Library/Application Support/Kaeso` |
| Linux | `$XDG_CONFIG_HOME/kaeso`；未设置或不是绝对路径时为 `~/.config/kaeso` |
| Windows | `%APPDATA%\Kaeso` |

`KAESO_CONFIG_DIR` 可指定其他文件夹。`kaeso instance list --json` 会以 `file` 输出该文件的路径。在 macOS 和 Linux 上，命令创建的文件夹仅供您本人使用（模式 `0700`），文件仅您本人可读（`0600`）。

## 文件格式

该文件是一个 UTF-8 编码的 JSON 对象。

#### `version`

整数 · 必填

格式的版本，目前为 `1`。`kaeso` 会拒绝版本更高的文件，并请您更新。

#### `current`

UUID 或 `null`

`kaeso` 命令所针对的实例的 `id`。在应用中打开实例不会改变它。

#### `instances`

数组

您的实例，按您的顺序排列：新实例排在最后，应用可以移动它们。

#### `id`

UUID · 必填

实例在本机上的标识，小写并带连字符。它永不改变，登录信息以它为名保存。

#### `name`

文本 · 必填

您对实例的称呼，1 到 100 个字符。

#### `url`

文本 · 必填

实例的源：协议、主机，以及非协议默认值时的端口，不带路径和末尾的斜杠。两个条目绝不会共用同一个源。

#### `added_at`

UTC 的 RFC 3339 时间 · 必填

实例的添加时间。

#### `last_opened_at`

UTC 的 RFC 3339 时间，或 `null`

您上次登录该实例、将其设为当前实例或在应用中打开它的时间。应用启动时打开最新的那个。

程序在写入文件时，会保留对象和每个实例中它不认识的所有字段。这样，应用就能在这些字段旁保存自己的字段。

## 应用中的列表

[Windows 和 Linux 版 Kaeso 应用](../console/desktop-app-windows-linux.md#与-kaeso-共享实例)读写同一个文件，并每秒检查两次变更。它把每个实例的 Cookie 和存储保存在以 `id` 命名的文件夹中。

`kaeso instance remove` 会把实例从列表中移除，应用随后删除该文件夹：应用在运行时立即删除，否则在下次启动时删除。在应用中移除实例，会从凭据存储和 `credentials.json` 中删除这里为它保存的登录，但不会在实例上结束该登录。

## 写入文件

多个程序可能同时更改列表，因此每个程序都遵循相同的步骤：

1. 打开同一文件夹中的 `instances.lock`，不存在时创建它，并对其加独占的建议锁：macOS 和 Linux 上为 `flock`，Windows 上为 `LockFileEx`。
2. 读取 `instances.json`。
3. 将新内容写入同一文件夹中的临时文件，再将其重命名为 `instances.json`。
4. 释放锁。

读取方不需要锁，因为重命名会一次性替换文件。`kaeso` 最多等待锁 10 秒。任何程序都不会删除 `instances.lock`。

## 本地安装

`kaeso up` 把每个安装保存在列表旁各自的文件夹 `local/<名称>` 中。文件夹里是[安装脚本](../self-hosting/installation.md)写入的内容：`compose.yaml`、包含该安装密码的 `.env`、`master-keys` 文件，以及记录端口的 `compose.override.yaml`。`docker.json` 记录存放其数据的 Docker。安装的数据保存在 Compose 项目 `kaeso-<名称>` 的 Docker 卷中。

列表中 `url` 为 `http://localhost:<端口>` 的实例就是该安装，端口取自安装的 `.env`。列表没有为它单设字段。

> [!IMPORTANT]
> 请把 `master-keys` 与数据一起备份。没有它，就无法读取该安装保存的机密。

## 登录信息保存在哪里

一次登录由访问令牌和刷新令牌组成。`kaeso` 会自行续期访问令牌，并把两者保存在系统的凭据存储中：

| 系统 | 存储 |
| --- | --- |
| macOS | 钥匙串 |
| Linux | Secret Service，例如 GNOME Keyring 或 KWallet |
| Windows | 凭据管理器 |

每个条目的服务为 `app.kaeso.cli`，账户为实例的 `id`。

安装较新的 `kaeso` 后，macOS 可能会询问它能否使用旧版本保存的登录信息。如果凭据存储两秒内没有响应，`kaeso` 会说明正在等待它（使用 `--json` 时，会在标准错误上输出事件 `waiting_for_credential_store`）；请选择**始终允许**，以免再次询问。两分钟内仍无响应时，它会以退出码 `1` 停止，并说明如何继续：在系统询问时允许 `kaeso`，或删除 `app.kaeso.cli` 条目后重新登录，或使用 `KAESO_CREDENTIAL_STORE=file`。

当凭据存储无法使用时，例如在没有 Secret Service 的服务器上，`kaeso` 会把登录信息保存在列表旁的 `credentials.json` 中，仅您本人可读。`kaeso whoami` 会显示登录信息保存在两者中的哪一个。由 `KAESO_CREDENTIAL_STORE` 决定：

| 值 | 登录信息保存到 |
| --- | --- |
| `auto` | 凭据存储；存储无法使用时保存到文件；存储没有响应时报错，但它未能及时接收的登录信息会保存到文件 |
| `keyring` | 仅凭据存储；没有它时命令失败 |
| `file` | 仅文件 |

> [!IMPORTANT]
> `credentials.json` 以明文保存令牌。请不要把它放进您共享的备份和镜像中，在 CI 中请优先使用 `KAESO_TOKEN`。

`kaeso logout` 会在实例上结束登录，并将其从凭据存储和文件中移除。

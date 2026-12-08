---
title: 命令
description: 每个 kaeso 命令及其选项、环境变量、JSON 输出和退出码。
order: 2
---

`kaeso` 接受一个命令及其选项：`kaeso <命令> [选项]`。`kaeso --help` 和 `kaeso <命令> --help` 会在终端中输出同样的参考内容。

```bash
kaeso instance list --json
```

## 适用于所有命令

#### `--instance`, `-i`

文本 · 默认值：当前实例

命令所针对的实例：名称、地址或 ID。名称不区分大小写。

#### `--json`

开关

在标准输出上以 JSON 输出结果，且从不提问（[JSON 输出](#json-输出)）。

#### `--help`, `-h`

开关

输出命令的帮助。`kaeso --version` 只输出版本；[`kaeso version`](#kaeso-version) 还会显示构建信息。

## 实例

#### `kaeso instance add <地址>`

选项：`--name`、`--no-use`

检查 Kaeso 是否在该地址响应，并将其添加到您的列表。不带协议的地址使用 HTTPS；本机或本地网络上的地址使用 HTTP。`--name` 设置名称，默认取自地址。两个实例不能同名。新实例会成为当前实例，除非您传入 `--no-use`。添加已在列表中的地址不会改变任何内容。

#### `kaeso instance list`

别名：`ls`

列出您的实例及其地址、是否已登录以及上次使用的时间。`*` 标记当前实例。

#### `kaeso instance use <实例>`

别名：`switch`

将某个实例设为当前实例。

#### `kaeso instance rename <实例> <名称>`

为实例改名，最多 100 个字符。

#### `kaeso instance remove <实例>`

别名：`rm` · 选项：`--yes`、`-y`

退出某个实例的登录，并将其从列表中移除。在终端中，命令会先询问；`--yes` 跳过询问。没有终端或使用 `--json` 时，它从不询问。

#### `kaeso instance current`

别名：`show`

显示命令所针对的实例。

## 登录

#### `kaeso login [实例]`

别名：`sign-in` · 选项：`--device`、`--no-browser`

通过浏览器登录。实例可以是列表中的某一个，也可以是新实例的地址，命令会将其添加；默认为当前实例。您指定的实例会成为当前实例。`--no-browser` 输出登录地址而不打开它。`--device` 显示一个验证码，供您在任意设备上打开实例的 `/device` 页面输入。

#### `kaeso logout`

别名：`sign-out`

在实例上结束登录，并将其从本机移除。

#### `kaeso whoami`

显示谁登录了该实例、登录信息保存在哪里，以及您的组织。

## 资源

#### `kaeso org list`

别名：`ls`

列出此登录可见的组织，以及您在其中的角色。

#### `kaeso project list`

别名：`ls` · 选项：`--org`、`--archived`、`--limit`

列出某个组织的项目。`--org` 接受组织的名称或 ID，仅当您属于多个组织时才需要。`--archived` 包含已归档的项目，`--limit` 在达到该数量后停止。

## 本地安装

这些命令需要 Docker（[在本机运行 Kaeso](local.md)）。除 `kaeso up` 和 `kaeso local` 外，它们都作用于 `--instance` 指定的安装，否则作用于当前实例对应的安装，或唯一的安装。

#### `kaeso up [名称]`

选项：`--port`、`--version`、`--no-open`、`--no-use`、`--no-updater`

启动该名称的安装，默认为 `local`。首次运行时会先安装 Kaeso，把它加入列表，设为当前实例，并打开设置链接。`--port` 设置端口，默认为 8080 起第一个空闲端口；`--version` 设置版本，默认为最新稳定版。`--no-open` 只输出设置链接，`--no-use` 保持当前实例不变，`--no-updater` 不启用更新器。

#### `kaeso down`

停止安装并保留数据。

#### `kaeso restart [服务…]`

重启安装，或只重启指定的服务，例如 `gateway`。

#### `kaeso status`

显示安装是否在运行、它的地址、版本和文件夹，以及每个服务的状态。

#### `kaeso logs [服务…]`

选项：`--follow`、`-f` · `--tail` · `--since` · `--timestamps`、`-t`

输出各服务的日志，默认为每个服务的最后 100 行。`--follow` 持续输出，`--tail` 设置行数，`--since` 接受 `10m` 这样的时长或时间戳。使用 `--json` 时，每行是一个包含 `service` 和 `line` 的对象。

#### `kaeso update`

选项：`--version` · `--yes`、`-y`

把安装更新到最新稳定版，或 `--version` 指定的版本。该命令从不切换到更早的版本。`--yes` 同意安装说明中列有手动步骤的版本；不加该选项且没有终端或使用 `--json` 时，这类更新以退出码 11 结束。

#### `kaeso admin <命令…>`

运行安装中 `kaeso-instance` 程序的命令，并原样传递其参数，因此 `kaeso` 的选项须写在 `admin` 之前。使用 `--json` 时，结果包含 `exit_code`、`stdout` 和 `stderr`。

#### `kaeso local list`

别名：`ls`

列出本机的安装及其状态、地址和版本。`*` 标记当前实例对应的安装。

#### `kaeso local remove [名称]`

别名：`rm` · 选项：`--yes`、`-y`

删除安装及其全部数据，并把它从列表中移除。在终端中，命令会要求您输入安装的名称；`--yes` 跳过询问。没有终端或使用 `--json` 时，只有加上 `--yes` 才会删除。

## 命令本身

#### `kaeso version`

显示版本、提交及其日期、命令所面向的系统、编译器、命令所在位置以及更新方式。使用 `--json` 时，字段为 `version`、`commit`、`commit_date`、`target`、`rustc`、`path`、`installed_by` 和 `upgrade_command`。

#### `kaeso upgrade`

选项：`--check`、`--to`、`--force`

校验下载内容后，用 `kaeso` 的最新版本覆盖您正在运行的命令（[更新命令](install.md#更新命令)）。`--check` 仅检查是否有新版本。`--to` 指定要安装的版本，也可以是较早的版本；`--force` 在该版本已在使用时重新安装。

如果命令是通过软件包安装的，`kaeso upgrade` 会以退出码 1 失败，并给出该软件包自己的更新方式。它从不改动实例。

#### `kaeso man`

选项：`--dir`

输出 `kaeso` 的手册页。`--dir` 则改为在该文件夹中为每个命令写入一页，例如 `kaeso-upgrade.1`。

#### `kaeso completions <shell>`

Shell：`bash`、`elvish`、`fish`、`powershell`、`zsh`

输出该 shell 的补全脚本（[设置方法](install.md#阅读手册和补全命令)）。

## 环境变量

#### `KAESO_INSTANCE`

文本

要使用的实例，同 `--instance`。两者都设置时，以选项为准。

#### `KAESO_TOKEN`

文本

用于替代已保存登录的访问令牌。命令从不续期或保存它。

#### `KAESO_CREDENTIAL_STORE`

`auto`、`keyring` 或 `file` · 默认值：`auto`

登录信息的保存位置（[登录信息保存在哪里](instance-list.md#登录信息保存在哪里)）。

#### `KAESO_CONFIG_DIR`

路径

存放实例列表的文件夹，用于替代[系统的文件夹](instance-list.md#列表在哪里)。

#### `KAESO_DOWNLOAD_URL`

URL · 默认值：`https://github.com/logicplanes/kaeso/releases`

Kaeso 发布版本的一份副本，`kaeso upgrade` 和安装程序从这里下载。必须使用 HTTPS。

#### `KAESO_LANG`

`en`、`de` 或 `zh` · 默认值：系统语言

帮助、消息和错误的语言。JSON 键和错误代码在每种语言中都相同。

#### `NO_COLOR`

任意非空值

关闭颜色。命令只在终端中使用颜色。

## JSON 输出

使用 `--json` 时，成功的命令会在标准输出上输出一个 JSON 文档；`--help` 和 `--version` 仍为纯文本。列表是带有具名数组的对象，例如 `instances`、`organizations` 或 `projects`，以便日后添加字段。

失败的命令不会在标准输出上输出任何内容，而是在标准错误上输出此对象：

```json
{
  "error": {
    "code": "sign_in_needed",
    "exit_code": 4,
    "message": "您尚未登录 Example。",
    "hint": "请用 `kaeso login --instance \"Example\"` 登录。",
    "request_id": null
  }
}
```

当实例拒绝请求时，`request_id` 是实例的请求 ID。`kaeso login --json` 等待期间，会在标准错误上输出一行：`{"event":"authorize_url","url":…}`；使用 `--device` 时则是 `device_code` 事件，包含 `user_code`、`verification_uri`、`verification_uri_complete` 和 `expires_in`。 `kaeso up --json` 和 `kaeso update --json` 以同样的方式输出事件 `installing`、`pulling`、`starting` 和 `updating`。

## 退出码

| 代码 | JSON 中的 `code` | 含义 |
| --- | --- | --- |
| 0 | | 完成 |
| 1 | `failed` | 因其他原因失败 |
| 2 | `usage` | 命令、选项或值有误 |
| 3 | `no_instance` | 未选择实例，或指定的实例不在列表中 |
| 4 | `sign_in_needed` | 未登录，或登录已结束 |
| 5 | `permission_denied` | 此登录无权执行该操作 |
| 6 | `not_found` | 资源不存在 |
| 7 | `conflict` | 更改与资源的状态冲突 |
| 8 | `rate_limited` | 请求过多 |
| 9 | `unreachable` | 实例没有响应，或不是 Kaeso |
| 10 | `instance_error` | 实例出错 |
| 11 | `cancelled` | 您拒绝了询问或拒绝了登录 |

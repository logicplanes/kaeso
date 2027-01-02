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

#### `--events`

开关 · 需要 `--json` · 适用于 `up`、`down`、`restart`、`update`、`local servers` 和 `local remove`

每发生一件事就输出一行 JSON，供显示进度的程序使用（[事件](#事件)）。

#### `--help`, `-h`

开关

输出命令的帮助。`kaeso --version` 只输出版本；[`kaeso version`](#kaeso-version) 还会显示构建信息。

## 实例

#### `kaeso instance add <地址>`

选项：`--name`、`--no-use`

检查 Kaeso 是否在该地址响应，并将其添加到您的列表。不带协议的地址使用 HTTPS；本机或本地网络上的地址使用 HTTP。

`--name` 设置名称，默认取自地址。两个实例不能同名。新实例会成为当前实例，除非您传入 `--no-use`。空列表中的第一个实例始终会成为当前实例。添加已在列表中的地址不会改变任何内容。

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

通过浏览器登录。实例可以是列表中的某一个，也可以是新实例的地址，命令会将其添加；默认为当前实例。您指定的实例会成为当前实例。

`--no-browser` 输出登录地址而不打开它。`--device` 显示一个验证码，供您在任意设备上打开实例的 `/device` 页面输入。

#### `kaeso logout`

别名：`sign-out`

在实例上结束登录，并将其从本机移除。

#### `kaeso whoami`

显示谁登录了该实例、登录信息保存在哪里，以及您的组织。

## 编程工具

#### `kaeso setup [tool…]`

选项：`--org`、`--project`、`--models`、`--expires`、`--repo`、`--managed`、`--dry-run`、`--undo`、`--force`、`--yes`、`--no-status-line`、`--chain-status-line`、`--no-web-search`

将 `claude-code`、`codex`、`opencode` 和 `gemini-cli`（默认为本机找到的全部工具）连接到一个项目，为每个工具创建专属密钥并写入其设置。本机尚未登录实例时，会先登录。`--undo` 会恢复设置并归档密钥（[连接编程工具](setup.md)）。

#### `kaeso setup key <tool>`

选项：`--slot`

为调用此命令的工具输出 `claude-code` 或 `codex` 的密钥；`--slot` 指定仓库的设置。不会输出到终端。

#### `kaeso setup headers`

选项：`--parent`、`--dir`

以 JSON 请求头 `kaeso-repository` 和 `kaeso-branch` 输出当前文件夹、`--dir` 指定的文件夹，或（使用 `--parent` 时）运行此命令的程序所在文件夹中 Git 检出的仓库和分支；在检出之外输出 `{}`。Claude Code 和 `kaeso setup` 写入的 OpenCode 插件会运行它（[仓库和分支](setup.md#仓库和分支)）。

#### `kaeso setup status`

选项：`--line`、`--slot`、`--then`

列出 `kaeso setup` 在本机设置的每个工具最接近用完的预算。`--line <tool>` 为工具状态栏输出一行简短信息，没有适用的预算时不输出；`--then` 先运行另一个状态栏命令，并在其输出之后显示 Kaeso 的部分（[Claude Code 状态栏中的预算](setup.md#claude-code-状态栏中的预算)）。

## 资源

管理实例内容的命令对每种资源的写法都相同：`kaeso <资源> <动词>`。大多数资源也接受复数形式，例如 `kaeso keys list`。`kaeso <资源> <动词> --help` 列出一个命令的全部选项。

```bash
kaeso key list --project "Checkout assistant"
kaeso key create deploy --expires 90
```

### 各命令的共同之处

#### `list`, `show`, `create`, `update`, `delete`

别名：`ls` 对应 `list`，`get` 对应 `show`，`rm` 对应 `delete`

只要实例提供，每种资源都使用这些动词。只能归档而不能删除的资源使用 `archive`。`show`、`update` 和 `delete` 接受名称或 ID；两个资源同名时，命令会要求提供 ID。

#### `--org`, `--project`

文本 · 默认：您唯一的组织及其唯一的项目

命令所操作的组织和项目，可用名称或 ID。仅当您属于多个组织时才需要 `--org`，仅当组织有多个项目时才需要 `--project`。

#### `--limit`, `--after`

用于实例分页返回的列表 · 默认：全部

`--limit` 让列表在达到该行数后停止。还有剩余时，命令会输出可传给 `--after` 的游标；使用 `--json` 时它是 `next_cursor`。

#### `--yes`, `-y`

开关

跳过命令在删除、归档或替换密文之前的确认。没有终端或使用 `--json` 时，命令从不询问；未传入 `--yes` 时以退出码 `2` 失败。

#### `--body`

JSON 文本、`@文件`，或用 `-` 表示标准输入

以 JSON 给出资源，用于字段多于选项的资源：自定义服务商、防护规则、MCP 服务器、提示词版本和评估。字段与 [Platform API](../api/platform-api.md) 的相同。同时传入的选项优先于请求体中的同名字段。

#### `--output`, `-o`

路径 · 用于 `export`

将导出内容写入文件，而不是标准输出。

### 密文

创建或替换密文的命令只输出它一次：`key create`、`key rotate`、`source create`、`source rotate`、`guardrail secret`、`webhook create`、`webhook secret` 和 `shared-link create`。使用 `--json` 时，密文是结果中的一个字段。其他命令都不会再次显示它，命令也从不把它写入文件或日志。

`provider-key create` 和 `provider-key replace` 从 `--secret-file` 读取服务商的密钥，可以是文件，或用 `-` 表示标准输入。这样密钥就不会出现在 shell 的历史记录中。

### 组织和项目

#### `kaeso org`

动词：`list`、`show`、`update`、`delete`、`restore`、`leave`

您所属的组织。`update` 设置 `--name`、`--currency` 和 `--limits-time-zone`。`delete` 安排删除组织，`restore` 在宽限期内撤销删除。

#### `kaeso project`

动词：`list`、`show`、`create`、`update`、`archive`

组织的项目。`list --archived` 包含已归档的项目。`update` 设置 `--name` 和 `--retries`。

### 人员和访问

#### `kaeso member`

动词：`list`、`show`、`add`、`update`、`remove`

组织的成员，加上 `--project` 则是项目的成员。`add` 把组织的成员加入项目。`--role`、`--add-right` 和 `--remove-right` 决定成员可以做什么。

#### `kaeso invite`

动词：`list`、`show`、`create`、`resend`、`delete`

加入组织的邀请。`create` 接受电子邮件地址和 `--role`。

#### `kaeso group`

动词：`list`、`show`、`create`、`update`、`grants`、`add`、`remove`、`delete`

组织的组，来自 SCIM、登录或在 Kaeso 中创建。`list --member` 列出某人所在的组。`grants` 设置组授予的组织角色（`--role`）和项目中的角色（`--projects`，JSON 格式，每个项目可带模型列表）；它会替换组之前授予的内容。`add` 和 `remove` 更改在 Kaeso 中创建的组的成员；其他组的成员由 SCIM 和登录决定。[组如何运作](../console/groups.md)

#### `kaeso role`

动词：`list`、`show`、`create`、`update`、`delete`

内置角色和自定义角色。`create` 接受 `--scope`（`org` 或 `project`）和角色的 `--rights`。

CLI 以智能体身份登录。即使您是组织所有者，智能体也无法授予 `tools.use`。[请在控制台管理含此权限的角色](../console/members-and-roles.md#创建自定义角色)。

#### `kaeso key`

动词：`list`、`show`、`create`、`rename`、`rotate`、`networks`、`enable`、`disable`、`archive`

项目的 API 密钥。`list --mine` 列出您在所有项目中的密钥，`archive --mine` 可归档其中一个，无需管理项目密钥的权限。`create --service-account` 让密钥归属于服务账号。`--expires` 让新密钥在 1、7、30 或 90 天后，或在 `2027-03-31` 这样的日期（按实例时区）开始时失效；不指定则永不过期，组织或项目可禁止这样做。`rotate` 替换密钥，`--grace-hours` 让旧密钥在这段时间内继续有效。

#### `kaeso service-account`

动词：`list`、`show`、`create`、`update`、`archive`

项目的服务账号。`archive` 同时归档该账号的密钥。

#### `kaeso platform-key`

动词：`list`、`show`、`enable`、`disable`、`archive`

组织用于 Platform API 的平台密钥。

### 服务商和模型

#### `kaeso provider`

动词：`list`、`custom list`、`custom show`、`custom create`、`custom update`、`custom delete`

Kaeso 支持的服务商，以及 `custom` 下组织的自定义服务商；`create` 和 `update` 以 `--body` 接受它们。

#### `kaeso provider-key`

动词：`list`、`show`、`create`、`update`、`replace`、`check`、`default`、`assign`、`delete`

组织保存的服务商密钥。`check` 向服务商询问密钥是否可用，`default` 把它设为该服务商的默认密钥，`assign` 指定使用它的项目。

#### `kaeso model`

动词：`list`、`show`、`add`、`update`、`search`、`check`、`delete`

项目的模型目录。`search` 查找项目可以添加的模型，`add` 用 `--provider` 添加一个。`check` 向服务商询问它们仍然提供哪些模型。

#### `kaeso alias`

动词：`list`、`show`、`create`、`update`、`delete`

项目的别名。`--model` 把每个请求发往一个模型；`--route` 以 JSON 接受完整的[别名路由](../concepts/alias-routes.md)。

#### `kaeso limit`

动词：`list`、`show`、`create`、`update`、`delete`

组织的限额和预算，加上 `--project` 则是项目的。`create` 接受 `--kind`、`--amount` 和 `--period`；`--hard` 拒绝超出限额的请求，`--alert-at` 设置发出通知的百分比。不带 `--project` 时，`--group` 统计某个组的成员，合并统计，或加上 `--each-member true` 每人单独计算。`list` 和 `show` 会显示此类限额适用的组，即 `组 Engineers` 或 `Engineers 的每个成员`；无权查看组织中的组的登录会看到组的 ID。

#### `kaeso agent-protection`

动词：`show`、`update`

加上 `--project`，查看和更改项目如何保护其智能体会话免受循环、重复错误、停滞和请求激增的影响。`update` 只更改所指定的内容：`--repeats`、`--errors`、`--stalls` 和 `--bursts` 接受 `off`、`alert`、`slow` 或 `stop`，`--repeats-after` 等选项设置连续多少次触发规则，`--recommended` 以 Kaeso 的推荐设置为起点（[智能体防护](../console/agent-protection.md)）。

#### `kaeso session`

动词：`list`、`stop`、`resume`

加上 `--project`，`list` 列出当前被停止或减速的智能体会话。`stop <session>` 按客户端发送的会话 id（例如 Claude Code 的）停止会话：其正在运行的请求会结束，之后的请求会被拒绝，直到 `--minutes` 过去或 `resume <session>` 让它继续。需要 `sessions.stop` 权限。

#### `kaeso price`

动词：`list`、`history`、`set`、`unset`、`cancel`

项目为其模型支付的价格（[项目价格](../concepts/currencies.md#项目价格)）。`set` 接受服务商、`--model`、以 `--currency` 计、每百万 Token 的价格（如 `--input` 和 `--output`）和每次网页搜索的价格 `--search`，以及对未指定价格按 KPMR 价格计算的 `--percent`；不带 `--model` 时适用于该服务商的所有模型；`--starts` 设置以后的开始时间；`--body` 以 JSON 添加长上下文价格和其他按单位价格，例如 `{"prices":{"price_tiers":[…]}}`。新价格会整体取代当前生效的价格，因此请列出所有要保留的价格。`unset` 结束价格，`cancel` 在计划的价格生效前将其取消。

### 用量和日志

#### `kaeso usage`

动词：`today`、`show`、`split`、`timeline`

组织的请求、Token 和费用，加上 `--project` 则是项目的。`--from` 和 `--to` 设置时间范围，取值为按实例时区的日期，如 `2026-01-31`、`today` 或 `yesterday`；`--by` 设置分组方式。费用带有货币。在接受时间的选项中（如 `kaeso request` 和 `kaeso audit`），也可以填日期；`--to` 填日期时包含当天。`today` 显示今天与平常一天的对比、预计的月底结果以及待处理事项的数量。`split` 列出 `--by` 中最大的 `--top` 个分组和其他，并显示各自相对上一时段的变化；`--top-by` 决定按什么判断分组大小。

#### `kaeso request`

动词：`list`、`show`、`follow`、`export`、`errors`

项目记录的请求。`list`、`follow` 和 `export` 使用相同的筛选条件，例如 `--status`、`--failed`、`--model`、`--key` 和 `--min-cost`。`follow` 在每个请求开始和结束时输出它，直到您按下 Ctrl+C；使用 `--json` 时每行输出一个 JSON 事件。`export` 写出 NDJSON，`errors` 按原因汇总失败的请求。

#### `kaeso audit`

动词：`list`、`show`、`export`

组织的审计事件，加上 `--project` 则是项目的。`--actor`、`--action`、`--target`、`--from` 和 `--to` 用于筛选；`--actor` 接受成员的邮箱地址，或者用户或密钥的 ID。表格以邮箱地址显示成员，以名称显示智能体。`export` 写出 NDJSON。

### 项目的其他资源

#### `kaeso prompt`

动词：`list`、`show`、`create`、`update`、`archive`、`versions`、`publish`

项目的提示词库。`publish` 添加一个以 `--body` 给出的版本。

#### `kaeso dataset`

动词：`list`、`show`、`create`、`update`、`archive`、`items`、`export`

项目的数据集。`export` 写出 JSON Lines，每行一个条目。

#### `kaeso eval`

动词：`list`、`show`、`start`、`cancel`、`export`

项目的评估。`start` 以 `--body` 接受评估，`export` 把结果写成 CSV。

#### `kaeso source`

动词：`list`、`show`、`create`、`update`、`rotate`、`archive`

项目的来源，用于接收其他工具发来的请求。`create` 接受 `--kind`。

### 组织的其他资源

#### `kaeso guardrail`

动词：`list`、`show`、`create`、`update`、`secret`、`delete`

组织的防护规则，以 `--body` 给出。`secret` 为防护规则生成新的签名密文。

#### `kaeso mcp-server`

动词：`list`、`show`、`create`、`update`、`refresh`、`tools`、`delete`

组织的 MCP 服务器，以 `--body` 给出。`refresh` 重新读取服务器的工具，`tools` 列出这些工具。

#### `kaeso webhook`

动词：`list`、`show`、`create`、`update`、`test`、`secret`、`deliveries`、`delete`

组织的 Webhook。`list`、`show` 和 `deliveries` 可用于有权查看 Webhook 的登录；其他命令需要平台密钥（[仅限控制台](#仅限控制台)）。`create` 接受 `--url` 和 `--events`；`kaeso webhook create --help` 会列出所有事件。`test` 发送一个测试事件，`deliveries` 列出最近发送的内容。

#### `kaeso shared-link`

动词：`list`、`create`、`update`、`delete`

向组织外的人共享用量的链接。`create` 接受 `--kind`，并只输出链接一次；如需再次复制其地址，请在控制台中打开**共享链接**。`update` 接受 `--title`、`--audience` 和 `--show-costs`，其他字段可通过 `--body` 提供，地址保持不变。

#### `kaeso security`

动词：`show`、`require-2fa`、`key-lifetime`

组织的安全设置。`require-2fa` 接受 `true` 或 `false`，`key-lifetime` 接受新 API 密钥最长的有效天数。

#### `kaeso scim`

动词：`show`

SCIM 预配的状态。

### 实例

这些命令需要实例管理员，并且其登录已获得实例的权限。

#### `kaeso system show`

显示实例的版本及其各部分的状态。

#### `kaeso system settings`

动词：`show`、`update`

实例的设置：谁可以创建账户和组织、允许的域名、时区、日志保留多久、组织的删除以及共享链接。

#### `kaeso system user`

动词：`list`、`show`、`deactivate`、`reactivate`

实例的用户。`list` 接受 `--search` 和 `--state`。

#### `kaeso system org`

动词：`list`、`show`、`create`、`rename`、`delete`、`restore`

实例的所有组织。`create --owner` 为其他人创建组织。

#### `kaeso system audit`

选项：`--actor`、`--action`、`--from`、`--to`、`--limit`、`--after`

列出实例的审计事件，最新的在前。

### 任意端点

#### `kaeso api <方法> <路径>`

选项：`--query`、`-q` · `--body` · `--output`、`-o`

以您的身份调用 [Platform API](../api/platform-api.md) 的任意端点。方法是 `get`、`post`、`put`、`patch` 或 `delete`，路径是 `/platform/v1/` 之后的部分。`--query 名称=值` 添加一个查询参数，可以重复。命令按原样输出 JSON 响应，其他响应也保持不变。

```bash
kaeso api get orgs/org_01hw/rights
```

### 仅限控制台

命令的登录是您账户的一个智能体，而实例会拒绝智能体执行某些操作。请在控制台中完成这些操作：

- 创建自己的组织。
- 创建或轮换平台密钥。
- 您自己的会话和智能体。
- 组织的单点登录和允许的网络。
- SCIM Token。
- 任命实例管理员和删除实例的用户。
- 在**设置** › 您的组织 › **Webhook** 中添加、更改、测试和删除 Webhook，以及更换其签名密钥。
- 在**服务商**中添加以网关自身 AWS 身份登录的服务商密钥，以及更换其密钥内容。
- 授予组织角色 Admin，以及更改拥有智能体无法获得的权限的成员、服务账号或角色，例如内置项目角色的 `tools.use`（[权限](../concepts/rights.md#不会授予智能体的权限)）。

Webhook 也接受[平台密钥](../api/platform-api.md#身份验证)：将 `KAESO_TOKEN` 设为该密钥，并用 `--org` 提供组织的 ID。没有平台密钥时，`kaeso webhook create`、`update`、`test`、`secret` 和 `delete` 不会向实例发送任何请求；它们会给出控制台页面并以 `5` 退出。

## 本地安装

这些命令需要 Docker（[在本机运行 Kaeso](local.md)）。除 `kaeso up` 和 `kaeso local` 外，它们都作用于 `--instance` 指定的安装，否则作用于当前实例对应的安装，或唯一的安装。

#### `kaeso up [名称]`

选项：`--port`、`--version`、`--no-open`、`--no-use`、`--no-updater`、`--local-servers`

启动该名称的安装，默认为 `local`；如果 Docker 未运行，会先启动 Docker。命令也会启动缺少的服务，并先清理更新留下的容器：服务另有容器时将其删除，仅有这一个时恢复其名称。数据会保留。如果更新在比 `compose.yaml` 所写更新的版本迁移数据库之后中断，命令会继续使用该版本，因为旧版本无法在这些数据库上运行。如果您在较新版本运行时放回较旧的 `compose.yaml`，且两者之间没有迁移，命令会启动较旧的版本。首次运行时会先安装 Kaeso，把它加入列表，设为当前实例，并打开设置链接。`--port` 设置端口，默认为 8080 起第一个空闲端口；`--version` 设置版本，默认为最新稳定版。`--no-open` 只输出设置链接，`--no-use` 保持当前实例不变（列表为空时除外），`--no-updater` 不启用更新器。`--local-servers` 允许新安装[访问您电脑上的服务器](local.md#访问您电脑上的服务器)；不带此选项时，命令会在终端中询问，否则保持关闭。

#### `kaeso down`

停止安装并保留数据。

#### `kaeso restart [服务…]`

重启安装，或只重启指定的服务，例如 `gateway`；如果 Docker 未运行，会先启动 Docker。如果安装像 `kaeso up` 那样继续使用更新的版本，则所有服务都会切换到该版本。

#### `kaeso status`

显示安装是否在运行、它的地址、版本和文件夹，以及每个服务的状态：服务有多个容器时显示最差的状态，没有容器时在 JSON 中为 `missing`。安装在运行但状态异常时，命令输出相同内容并以退出码 10 结束，便于脚本判断。已停止或正在启动的安装以 0 结束；使用 `--json` 时可通过 `state` 区分。`left_over` 列出更新留下的容器，`installing` 是安装不完整期间更新器正在安装的版本。`local_servers` 为 `on`、`off`，或在 `compose.override.yaml` 被手动修改过时为 `by_hand`。

#### `kaeso logs [服务…]`

选项：`--follow`、`-f` · `--tail` · `--since` · `--timestamps`、`-t`

输出各服务的日志，默认为每个服务的最后 100 行。`--follow` 持续输出，`--tail` 设置行数，`--since` 接受 `10m` 这样的时长或时间戳。使用 `--json` 时，每行是一个包含 `service` 和 `line` 的对象。执行 `kaeso down` 之后，或服务没有容器时，没有日志可显示，命令以退出码 1 结束。

#### `kaeso update`

选项：`--version` · `--yes`、`-y`

把安装更新到最新稳定版，或 `--version` 指定的版本；如果 Docker 未运行，会先启动 Docker。该命令从不切换到更早的版本。`--yes` 同意安装说明中列有手动步骤的版本；不加该选项且没有终端或使用 `--json` 时，这类更新以退出码 11 结束。

#### `kaeso admin <命令…>`

运行安装中 `kaeso-instance` 程序的命令，并原样传递其参数，因此 `kaeso` 的选项须写在 `admin` 之前。使用 `--json` 时，结果包含 `exit_code`、`stdout` 和 `stderr`。

#### `kaeso local list`

别名：`ls`

列出本机的安装及其状态、地址和版本。`*` 标记当前实例对应的安装。

使用 `--json` 时，如果最新稳定版比已安装的版本新，`update` 会给出该版本。命令最多每六小时在 GitHub 上查询一次；如果 GitHub 没有响应，则在五分钟后再次查询。等待时间不超过两秒。`local_servers` 与 [`kaeso local servers`](#kaeso-local-servers-onoff) 显示的内容相同；首次启动会决定它，在此之前为 `null`。

#### `kaeso local check`

显示本机有哪个 Docker、Kaeso 能否在其中运行，以及从 8080 起第一个空闲的端口。它不启动任何内容，在两秒内给出结果，即使 Kaeso 无法运行也以 0 结束。使用 `--json` 时，`docker` 包含 `state`（`running`、`stopped`、`missing` 或 `not_allowed`）、`engine`、`version`、`compose`、`memory` 和 `free`。`found` 列出本机的 Docker 引擎，`problems` 为每个问题给出 [`reason`](#事件)、`message` 和 `hint`。`local_servers` 说明可以允许新安装访问哪些[您电脑上的服务器](local.md#访问您电脑上的服务器)：`all` 表示全部，`open` 表示并非仅监听 `127.0.0.1` 的服务器；在 [rootless Docker](local.md#rootless-docker) 中为 `null`，需要先在其自身的设置中允许。

#### `kaeso local servers [on|off]`

允许该安装的自定义服务商和 MCP 服务器访问您电脑上的所有服务器，或取消允许；如果安装正在运行，会重启网关（[访问您电脑上的服务器](local.md#访问您电脑上的服务器)）。不带 `on` 或 `off` 时，命令显示当前设置。使用 `--json` 时，`local_servers` 为 `on`、`off` 或 `by_hand`，`host` 是地址中要输入的名称，`address` 是唯一允许的地址。

#### `kaeso local remove [名称]`

别名：`rm` · 选项：`--yes`、`-y`

删除安装及其全部数据，并把它从列表中移除。在终端中，命令会要求您输入安装的名称；`--yes` 跳过询问。没有终端或使用 `--json` 时，只有加上 `--yes` 才会删除。使用 `--yes` 时，名称必须是安装自身的名称，列表中实例的名称无效。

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

用于替代已保存登录的访问令牌，或平台密钥（需要在 `--org` 中提供组织的 ID）。命令从不续期或保存它。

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

当实例拒绝请求时，`request_id` 是实例的请求 ID。`kaeso setup` 和 `kaeso setup --undo` 会逐个设置或撤销每个工具：部分工具失败时，标准输出仍包含每个工具的结果，标准错误则包含决定退出码的错误（[工具设置无法修改时](setup.md#工具设置无法修改时)）。`kaeso login --json` 等待期间，会在标准错误上输出一行：`{"event":"authorize_url","url":…}`；使用 `--device` 时则是 `device_code` 事件，包含 `user_code`、`verification_uri`、`verification_uri_complete` 和 `expires_in`。 `kaeso up --json` 和 `kaeso update --json` 以同样的方式输出事件 `installing`、`pulling`、`starting` 和 `updating`，并在启动 Docker 之前输出 `starting_docker`（包含 `engine`）。等待安装的更新器时，命令会在每一步输出 `waiting_for_updater`，包含 `version` 和 `step`；删除更新留下的容器之前输出 `removing_left_over`，包含 `containers`；放弃已无人处理的更新时输出 `update_set_aside`（[更新本地安装](local.md#更新)）。系统的凭据存储超过两秒未响应时，任何命令都会输出 `{"event":"waiting_for_credential_store"}`（[登录信息保存在哪里](instance-list.md#登录信息保存在哪里)）。

### 事件

`--events` 供需要显示 `kaeso up`、`down`、`restart`、`update`、`local servers` 或 `local remove` 进度的程序使用。使用后，所有内容都写到标准输出，每行一个 JSON 对象：

```bash
kaeso --json --events up
```

```json
{"event":"hello","protocol":1,"version":"{{version}}","steps":["docker","release","images","databases","gateway","answer"]}
{"event":"step","step":"images","state":"running","done":734003200,"total":1610612736,"unit":"bytes"}
{"event":"step","step":"images","state":"done"}
{"event":"note","reason":"memory_low","message":"…","hint":"…","details":{"memory":2000000000}}
{"event":"done","data":{"name":"local","state":"running"}}
```

- **`hello`** 最先出现，并列出预计的步骤。未列出的步骤仍可能出现，不需要的步骤则不会出现。
- **`step`** 说明某一步何时开始运行、何时完成。命令失败时，仍在运行的那一步就是失败的步骤。下载镜像时，如果 Docker 知道所有大小，`done` 和 `total` 以字节计，否则以镜像数计。
- **`note`** 说明值得注意但不会中止命令的情况。
- **`done`** 或 **`failed`** 最后出现。`data` 是不带 `--events` 时 `--json` 输出的内容，`error` 是上面的对象，并带有 `reason` 和 `details`。

请忽略您不认识的事件、步骤、原因和字段；后续版本会增加新的内容。请用安装自身的名称指定安装：使用 `--events` 时，列表中实例的名称无效。只有 `data` 包含设置链接，任何一行都不含密码或密钥。在创建第一个用户之前，`kaeso up` 每次启动都会给出新的链接。

步骤依次为 `docker`、`release`、`images`、`settings`、`databases`、`gateway` 和 `answer`。`kaeso down` 有 `stop`，`kaeso local remove` 有 `delete`。

> [!IMPORTANT]
> 命令运行期间，请保持其标准输入打开。关闭标准输入会取消命令，与 Ctrl+C 和 SIGTERM 相同。安装保持完整。取消的 `kaeso up` 会从中断处继续；在新版本启动之前取消的更新不会更改任何内容。

`reason` 是固定的名称；如果只有消息说明了情况，则为 `null`。以下与 Docker 有关：

| `reason` | 含义 | `details` |
| --- | --- | --- |
| `docker_missing` | 未安装 Docker | |
| `docker_stopped` | Docker 未运行或没有响应 | `engine`（命令启动了某个引擎时） |
| `docker_not_allowed` | 您的账户无权使用 Docker | |
| `docker_old` | Docker Engine 低于 28 版 | `version` |
| `other_docker` | 安装的数据在另一个 Docker 中 | `answers`、`holds` |
| `windows_containers` | Docker 运行的是 Windows 容器，而不是 Linux 容器 | |
| `compose_missing` | 未安装 Docker Compose | |
| `compose_old` | Docker Compose 低于 2.24 版 | `version` |
| `architecture` | Kaeso 没有适用于本机的镜像 | |
| `memory_low` | Docker 的内存不足 4 GB | `memory` |
| `disk_full` | Docker 的磁盘空间不足 | `needed`、`free` |

对于 `other_docker`，`answers` 是当前响应的 Docker，`holds` 是存放数据的 Docker，两者都包含 `engine` 和 `context`。未知时 `holds` 为 `null`。

以下与安装有关：

| `reason` | 含义 | `details` |
| --- | --- | --- |
| `name_invalid` | 安装不能使用此名称 | |
| `port_taken` | 端口已被占用 | `port` |
| `release_unreachable` | 无法下载该版本 | |
| `release_unknown` | 没有此版本 | `version` |
| `image_unreachable` | 无法下载镜像 | |
| `did_not_start` | 某个服务未能进入健康状态 | `service` |
| `no_answer` | 服务正在运行，但 Kaeso 没有响应 | `url` |
| `steps_by_hand` | 该版本需要手动步骤 | `version`、`notes` |
| `never_back` | 安装已是更新的版本 | `installed`、`version` |
| `update_running` | 更新器正在安装版本 | `version`、`step` |
| `local_servers_unreachable` | 此 Docker 的容器无法访问这台电脑 | |
| `local_servers_not_in_effect` | 选择已保存，但网关可能仍按之前的设置运行 | |
| `cancelled` | 命令已取消 | |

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

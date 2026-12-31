---
title: 更新
description: 网关如何检查新版本、一个版本附带什么，以及更新器如何验证并应用它。
order: 5
---

网关发现新版本并请求更新器应用；更新器验证版本并替换容器。[升级](../../self-hosting/upgrades.md)介绍运维人员看到的内容。本页介绍各部分之间的协议及其背后的检查。

```mermaid
flowchart TD
  accTitle: 实例如何得知新版本并完成更新
  accDescr: 网关从 update.kaeso.app 获取版本列表，把更新状态保存在 PostgreSQL 中，并通过内部网络 updates 用 bearer 令牌让更新器开始更新。更新器从 github.com 获取 release.json 和 compose.yaml，从 api.github.com 获取证明，从 ghcr.io 获取镜像。它只通过内部网络 docker 上的 docker-proxy 访问 Docker；它启动的 compose 运行器也是如此，运行器以只读方式读取实例文件夹并运行 Docker Compose。docker-proxy 只通过 docker-filter 访问 Docker 套接字，docker-filter 检查每个调用要求的内容。更新器写入维护标志，Caddy 读取该标志来提供更新页面和 JSON 503 应答。
  feed[update.kaeso.app]:::outside
  github[GitHub]:::outside
  subgraph server [您的服务器]
    gateway[网关]:::accent
    postgres[(PostgreSQL)]
    updater[更新器]
    runner[Compose 运行器]
    folder[(实例文件夹)]
    proxy[docker-proxy]
    socket[Docker 套接字]
    flag[(维护标志)]
    caddy[Caddy]
  end
  feed -- 版本 --> gateway
  gateway --> postgres
  gateway -- 开始更新 --> updater
  github -- 版本文件、<br>证明和镜像 --> updater
  updater -- 网络 docker --> proxy -- 仅通过 docker-filter --> socket
  updater -- 启动 --> runner
  folder -- 只读 --> runner
  runner -- 网络 docker --> proxy
  updater --> flag
  flag -- 更新页面 --> caddy
```

## 版本源

`update.kaeso.app` 是在本仓库之外运行的服务，读取 GitHub 上的版本。`v1/releases.json` 以 GitHub 版本 API 的格式列出最新的版本，并始终包含最新的稳定版。该服务把说明截断到 64 KiB，并让整个文件小于 3 MiB，因为网关最多读取 4 MiB。每个版本的 `release.json` 逐字节镜像到 `download/v<version>/` 下，因为网关只从其版本源自身的源获取清单。

每个条目还带有 `art`，即 update.kaeso.app 为该版本一次性选定并永久保留的配图。它由一种风格、一套调色板和一个种子组成，由 UI 库的 `ReleaseArt` 绘制。每个新版本都以 `glow` 风格绘制：深色背景上的白色版本名，由十二种光色之一的一团光照亮，与 kaeso.app 上的版本文章一致。更早的版本保留它们已有的扁平几何配图。早于 `glow` 的网关不认识它，不会为这样的版本保存配图；升级之后，它的第一次检查会读取完整列表，从此保留配图。网关把它为某个版本看到的第一个 `art` 存入 `update_releases.art`，之后从不替换。`me/whats-new` 返回它，版本没有配图时控制台根据版本号绘制一幅。

`v1/releases.json` 的每个响应（包括 `304`）都带有 `Kaeso-Stars` 头，即 logicplanes/kaeso 在 GitHub 上的星标数。网关在内存中保留最近一次成功检查得到的数字，并在 `instance/updates` 中以 `github_stars` 返回。没有该头时（例如来自镜像站点），它为 `null`。控制台不显示它。

## 网关

`services/updates.rs` 和 `update_check` 任务负责查找新版本。该任务每分钟询问一次下一次检查是否到期（`update_settings.next_check_at`）。

- **列表。** 一次检查带着 `If-None-Match` 获取 `releases_url?per_page=50`，并沿着下一页链接继续，最多十页，因为版本源不按版本顺序列出版本。它与 `v1/releases.json` 一样，会略过草稿以及名称以 `(withdrawn)` 结尾的预发布版本。列表有变化时，在一个事务中替换 `update_releases`。ETag 只对读取该列表的版本有效（`update_settings.etag_version`）：另一个版本的第一次检查不带它请求，从而补上更早版本无法读取的内容，例如较新风格的配图。
- **清单。** 对每个比当前运行版本更新的版本，检查会获取并保存它的 `release.json`，或者保存无法获取的原因。每次检查最多获取十二份，同时获取四份，从最新的开始。清单只从 `https://github.com/logicplanes/kaeso/releases/download/` 获取，使用镜像时则从 `updates.releases_url` 的源获取，而且客户端从不跟随从 HTTPS 到 HTTP 的重定向。
- **时间。** `update_check` 任务每分钟运行一次，下一次检查在 5 分钟后，再加上一分钟内的随机时间，使各个实例不会同时请求。失败后至少隔 15 分钟，如果更新源的 `Retry-After` 或 GitHub 的 `x-ratelimit-reset` 要求更晚则更晚。但间隔从不超过一小时（`MAX_WAIT`），这是 GitHub 每小时速率限制最长会要求的时间。在此之前，`update_settings.blocked_until` 会推迟该任务的检查。实例管理员通过 `instance/updates/check` 发起的检查最多只在上次检查后等待一分钟。这样更新源无法阻止它，反复调用也不会频繁请求更新源。旧版本保存的等待时间同样最多算一小时。发生 panic 的任务算作失败，并在下一轮再次运行。
- **自动更新。** 当 `update_settings.mode` 为默认的 `automatic` 时，同一个任务用 `kaeso_update::schedule` 计算更新窗口；为 `manual` 时它不启动任何更新，只有 `apply` 会安装版本。窗口是实例 IANA 时区中的那个整点，通过 `jiff` 及其内置的时区数据计算，因此夏令时会让它移动。在窗口的那一小时内，如果上次成功检查已超过一小时且下一次检查已到期，任务会检查新版本。如果到目标版本的上一个任务以 `rolled_back`、`rollback_failed` 或 `needs_attention` 结束，任务会跳过该版本。否则它像 `apply` 一样启动计划的目标版本，设置 `update_jobs.automatic`，且不关联用户，并在同一个事务中于 `update_settings.auto_window_at` 占用该窗口，因此一个窗口最多启动一次更新。在此之前，该小时内的每次运行都会重试。更改方式或窗口，以及在自动更新时更改时区，会把 `auto_window_at` 设为当前时间，因此更改永远不会立即启动更新。

`kaeso_update::policy::plan` 决定提供哪个版本：所选通道上比当前运行版本更新的最新版本。版本源标记为预发布的版本一律算作预发布，无论其版本号如何。遇到新的主版本、任何被跨过的版本清单中有 `manual: true`，或者缺少清单时，该更新需要手动操作。目标版本的 `manual_since` 也会计入，因此即使网关从未见过某个被跨过的版本，更新仍会被标记为需要手动操作。该计划还需要目标版本和每个被跨过版本中最高的 `updater_protocol`，因为被跨过版本对 `compose.yaml` 的修改也包含在目标版本中。支持的协议低于此值或低于网关自身协议的更新器为 `outdated`，控制台会显示安装脚本的命令。

`update_jobs` 保存每次更新，一个唯一索引保证同一时间只有一行处于 `running`。`apply` 在调用更新器之前先提交这一行：

- 更新器拒绝（除 `202` 外的任何应答）或无法连接时，这一行立即以 `failed` 结束，原因为 `updater_refused` 或 `updater_unreachable`。
- 请求已发出但没有收到明确的应答时，这一行保持 `running`，由更新器自己的记录决定结果。
- 这一行运行期间，每次读取都会向更新器查询状态，并只记录一次结束，通常由替换后的新网关记录。
- 开始两分钟后更新器仍不知道的任务以 `interrupted` 结束。更新器一小时内都没有应答的任务以 `updater_unreachable` 结束。

## 版本附带的内容

Release 工作流构建 `kaeso-gateway`、`kaeso-console` 和 `kaeso-updater`，并为它们的构建来源生成证明。随后它写出 `release.json`（`scripts/release-manifest.mjs`），由一个只能看到这个文件的作业为它生成证明。同一步骤还写出该版本的 `compose.yaml`：即 `deploy/compose.yaml`，其中每个 Kaeso 镜像都固定到版本及其索引的摘要，例如 `ghcr.io/logicplanes/kaeso-gateway:1.4.2@sha256:…`。`release.json` 写明这个文件的哈希。

只有当 `release.json` 和每个镜像都能用 `gh attestation verify` 针对 `refs/heads/prod` 上的这个工作流以及 `release.json` 指明的提交通过验证时，才会创建版本：

```json
{
  "schema": 1,
  "version": "1.4.2",
  "commit": "5388ad0b98aa3d957fea99e200259842bf746680",
  "manual": false,
  "manual_since": "1.3.0",
  "updater_protocol": 2,
  "images": {
    "gateway": {
      "name": "ghcr.io/logicplanes/kaeso-gateway",
      "digest": "sha256:…"
    },
    "console": {
      "name": "ghcr.io/logicplanes/kaeso-console",
      "digest": "sha256:…"
    },
    "updater": {
      "name": "ghcr.io/logicplanes/kaeso-updater",
      "digest": "sha256:…"
    }
  },
  "compose": { "name": "compose.yaml", "sha256": "…" },
  "migrations": {
    "postgres": "20261017140001_updates",
    "clickhouse": "0002_usage_rollups"
  },
  "runs_beside": "1.3.2"
}
```

| 字段 | 含义 |
| --- | --- |
| `commit` | Release 工作流运行所在的提交，也是证明中指明的提交，而不是其上的版本提交（[提交与证明](../releasing.md#提交与证明)） |
| `manual` | 工作流的 **manual** 输入为真，或者按 `yaml` 包解析两个文件后，`docker-proxy` 或 `docker-filter` 服务（镜像和依赖关系除外）、`docker_filter` 卷或 `docker` 网络与上一个版本不同时为真 |
| `updater_protocol` | 该版本需要的更新器协议。自更新器能应用 `compose.yaml` 并替换自身起，每个版本都为 2 |
| `manual_since` | 截至本版本最新的 `manual: true` 版本，从上一个版本的 `release.json` 继承 |
| `migrations` | 该版本最新的 PostgreSQL 和 ClickHouse 迁移 |
| `runs_beside` | 在本版本迁移后的数据库上，其网关[能与本版本网关并行服务](#网关并行运行)的最早版本。如果上一个版本做不到，或无法确定，则省略。不认识该字段的更新器会忽略它 |

`kaeso_update::manifest` 解析该文件，拒绝其他 schema，并检查每个名称、摘要、迁移、`manual_since`、`runs_beside` 和提交。

## 更新器

`crates/kaeso-updater` 是一个运行在 8081 端口的小型服务器。`GET /healthz` 不需要令牌；`GET /v1/status`、`POST /v1/updates`（`{ "id", "version" }`）和 `GET /v1/updates/{id}` 需要带共享令牌的 `Authorization: Bearer`。它一次只执行一个更新，并把状态保存在 `/state/job.json` 中，每次变化后以原子方式写入。一次更新依次执行这些步骤（`engine.rs`）：

1. **验证。** 它先下载并验证 `release.json`，然后根据它检查正在运行的实例（[检查项](#更新器检查的内容)）。它在 `/state` 中保存本地 `compose.yaml` 的副本。如果该文件换上新镜像版本和摘要后与版本中的文件逐字节相同，本次更新就切换容器。否则就应用版本中的文件：它验证当前运行版本的 `release.json`，据此检查该版本的 `compose.yaml`，并要求本地文件与之相同，带不带摘要均可。
2. **下载。** 它按摘要拉取三个镜像，每个镜像的版本标签都必须与该版本一致。它以同样的方式验证当前运行版本的 `release.json` 并比较迁移。两者不同或无法获取该清单时，本次更新视为会迁移数据库。拉取镜像需要多久就可以持续多久，但 Docker 连续 2 分钟没有报告进度时会结束。要应用文件时，它随后写入新的 `compose.yaml` 并运行 `pull` 任务。
3. **切换。** 它写入维护标志。然后先控制台、再网关，停止容器，将其重命名为 `…-previous`，并按旧容器的设置创建新容器（`clone.rs`）。旧镜像带来的一切都会被丢弃，所以新镜像的环境变量、命令和健康检查生效。要应用文件时，则改由 `stop` 任务停止每个网关和控制台容器。
4. **迁移。** 它等待每个健康检查：控制台 2 分钟，网关的迁移 10 分钟，期限到时仍在等待的 Docker 调用也包括在内。崩溃、重启或容器停止会立即失败。要应用文件时，`up` 任务启动新配置并最多等待 10 分钟。
5. **上线。** 如果 `compose.yaml` 仍是它检查过的那份，它就写入新版本号和摘要，然后给镜像打标签，删除旧容器并清除维护标志。保存更新的结束状态后，它启动 `replace` 任务，不等待其完成。

切换之前的失败不会改变任何东西（`failed`）；如果更新已经写入新的 `compose.yaml`，会放回旧文件。切换之后的失败会重新启动旧容器并等待它们（`rolled_back` 或 `rollback_failed`）。如果更新应用了文件，回滚会写回旧文件，并用它运行 `stop` 和 `up`。

如果新网关可能已经迁移了数据库，则不做任何恢复：新的网关和控制台保留，更新以 `needs_attention` 结束。无法删除维护标志或 `…-previous` 容器时也是如此。如果 `compose.yaml` 无法写入或在更新期间被修改，更新仍以 `succeeded` 结束，原因为 `compose_unwritable` 或 `compose_changed`。

其他每个 Docker 调用都有各自的时限：报告版本、列出、检查、启动或重命名为 30 秒，停止为停止宽限期加 15 秒，创建、打标签或删除为 10 分钟。

启动时，更新器最多等待 Docker 两分钟。然后它等待之前遗留的每个 compose 运行器结束，并删除它们。它会完成处于 `online` 的更新，完成新网关变为健康的更新，并回滚其他所有更新。对于应用了文件的更新，如果其 `up` 任务正常结束就完成更新；如果新网关可能已经迁移了数据库，就再次运行 `up`；否则回滚。

### 网关并行运行

如果该版本只更改镜像，其迁移与当前运行版本相同或其 `runs_beside` 涵盖当前版本，并且每个网关容器都可以同时运行两份（没有发布端口，没有固定地址，也不使用主机或其他容器的网络，见 `clone.rs`），网关的切换方式就有所不同。记录中的 `beside` 会标明这一点。

1. 维护标志保持关闭，因此 Caddy 继续把请求发送给网关。控制台按上述方式切换。
2. 更新器把每个正在运行的网关重命名为 `…-previous`，然后以原名称启动其后继者。Caddy 通过网络别名 `gateway` 找到两者，连接被拒绝时使用另一个。
3. 所有新网关都健康且 `compose.yaml` 已写入后，更新器用 `SIGUSR1` 停止之前的网关，该信号让网关进行[交接](../../self-hosting/configuration.md#kaeso_shutdown_grace)。网关镜像上的标签 `app.kaeso.hands-over` 说明交接最多需要多少秒。没有该标签的网关会收到通常的信号，时间也与平时相同。在此期间，步骤为 `online`。

未能变为健康的新网关会被删除，从未停止过的旧网关则恢复原来的名称。如果新网关可能已经迁移了数据库，它会被停止并保留，更新以 `needs_attention` 结束：旧网关继续服务，但无法再次启动。如果更新器在中途重启，它会像平时一样完成或回滚更新。

只能运行一次的任务（例如报告、webhook 和清理）不会在两个网关中同时运行：每个任务都会获取一个 PostgreSQL 咨询锁，其编号在所有版本中都相同（`crates/kaeso-server/src/jobs/mod.rs`）。

`runs_beside` 由发布工作流确定（`scripts/side-by-side.mjs`）。它从最新的开始，依次为最近三个版本启动该版本自己的 Compose 包并使用它，然后在运行中的网关旁启动新网关。在持续的请求下，它通过每个网关进行更改，并在两个网关上检查结果：创建并归档的密钥、受邀后被移除的成员、日志记录的内容、防护规则、别名，以及两者共用的预算。迁移前开始的流必须完整结束，任何请求都不得失败，项目用量必须把每个请求恰好计入一次。遇到第一个失败的版本即停止，运行摘要会说明原因。该作业失败不会中止发布。

启动新网关之前，它还会在 Chromium 中打开新控制台的页面，此时后端只有旧网关（`scripts/side-by-side/pages.mjs`），与更新期间新网关变为健康之前的情形相同。摘要会列出每个出错的页面；如果是与上一个版本的网关一起时出错，运行会给出警告。这不会改变 `runs_beside`：如果更新为此停止旧网关，就会为了一个页面而中断所有请求。[页面必须能应对的情况](console.md#规则)是控制台的一条规则。

### 手动运行的命令

手动运行的 Docker Compose 会替换更新器正在切换的容器。因此 `kaeso update`、`up`、`down`、`restart` 和 `local remove` 在更改本地安装之前会先检查（`crates/kaeso-cli/src/local/updater.rs`）：

1. 用 `docker cp` 读取 `/state/job.json`，并查找该更新的 compose 运行器（在记录显示更新结束后，由它替换更新器）。这适用于每个版本，也不需要网关或 PostgreSQL。只要其中之一仍在工作，命令就会等待。
2. 停止更新器的容器并再次读取该文件。如果其间开始了一次更新，就启动更新器，由它自行结束该更新，然后再次等待。
3. 在更新器停止的状态下执行工作。Compose 先启动其他所有服务，最后启动更新器。出错、按下 Ctrl+C 或收到信号后，命令会重新启动更新器的容器。

如果更新尚未结束而更新器没有运行，命令会启动更新器，由它完成或回滚该更新，并等待其结束。如果这不成功、更新器在两分钟内未变为健康，或某一步骤超过一个半小时，命令会放弃该更新：停止更新器及其运行器，在该文件中将更新标记为失败并写入 `set_aside`，并删除维护标志。该标记表示新网关可能已经运行过，因此下次启动会先查询数据库，再决定是否启动较旧的版本。如果更新已写入新的 `compose.yaml` 但尚未启动其中的服务，旧文件也会恢复。否则更新器会在下次启动时继续该更新。

当 `compose.yaml` 写的版本比正在运行的网关旧时，`kaeso up`、`kaeso restart` 和安装脚本会将 PostgreSQL 与 ClickHouse 中的最后一次迁移，与较旧版本 `release.json` 中的迁移进行比较。如果数据库已超出该迁移，则继续使用较新版本。如果两个版本之间有迁移，但数据库中尚未体现，也是如此，因为 ClickHouse 在网关健康之后才会迁移。无法查明时，或更新器的记录写明已安装较新版本但从未写入 `compose.yaml` 时，也是如此。否则启动较旧的版本（`crates/kaeso-cli/src/local/forward.rs`）。

安装脚本的做法相同（`deploy/install.sh`）。两者在启动服务之前，都会先清理中断的更新留下的容器：Compose 以临时名称创建的新容器，例如 `499506a0bbcd_kaeso-console-1`，以及更新器的 `…-previous` 容器。它们都带有服务的标签，否则 Compose 会把它们当作该服务而失败。如果服务另有使用正式名称的容器，就删除遗留的容器；如果它是服务唯一的容器，则改为重命名，因为它可能在未命名的数据卷中保存着数据。不健康或失去 `docker-filter` 的 `docker-proxy` 也会被停止，以便在 `docker-filter` 之后重新启动。不会触及任何数据卷。

### 更新期间的 `docker compose up`

直接运行 `docker compose up` 时，Kaeso 的任何代码都不会运行，因此无法等待。它读取现有的 `compose.yaml`，并与服务的容器进行比较：

| 步骤 | Compose 的行为 | 随后的结果 |
| --- | --- | --- |
| **验证**、**下载** | 不做任何事，或在 `.env` 更改后重新创建容器 | 更新器在停止服务的容器之前才读取它们，因此切换的是新创建的容器。如果它们已运行其他版本，则停止更新 |
| **切换**、**迁移** | 保留符合该文件的 `…-previous`，并删除新容器。Compose 5.5 及更早版本还会启动旧容器。`.env` 更改后两者都不符合，因此会再创建一个旧版本的容器 | 更新器会恢复新容器，最多三次 |
| 应用新文件 | 与 Compose 运行器同时启动新版本，其中一方会因容器名称冲突而失败 | 更新以 `needs_attention`、`rollback_failed` 或 `failed` 结束，由安装脚本或 `kaeso up` 修复 |

新容器启动期间，更新器每次轮询都会检查所切换服务是否有其他容器在运行，并将其停止，因此旧网关在正在迁移的数据库上运行的时间不会超过一次轮询。更新器会在进入 `online` 之前恢复缺少的容器，在删除 `…-previous` 容器之后再检查一次，在中途重启后也会如此。如果新网关反复被删除，并且可能已迁移数据库，更新以 `needs_attention` 结束。否则会恢复旧容器，或 Compose 代替它们创建的容器。

Compose 也可能在更新结束之后才删除新容器。网关被要求停止时，会先完成正在运行的 PostgreSQL 迁移或请求，Docker 要等到 75 秒的停止超时结束后才会终止它。那时更新可能已以 `succeeded` 结束。因此，更新器会继续检查，时长比停止超时多 60 秒。如果 Docker 终止或删除了某个服务最后一个新版本容器，或其位置上是旧版本的容器，更新会回到 `online` 步骤的 `running` 状态，并在容器恢复后再次结束。在此之前，Kaeso 不会响应。

此时更新器通常已经替换了自己。新的更新器会读取记录并继续检查。它没有可供复制的旧容器，因此由 Compose 根据新的 `compose.yaml` 启动网关和控制台。

在此期间由人做出的决定会保留：

- 被要求停止并自行退出的服务会保持停止状态。
- 只要该服务还有其他容器在运行（例如减少网关数量之后），就不会增加容器。
- 对于其他命令已创建但尚未启动的容器，更新器不会干预。
- 出现以下情况时，检查即结束：更新器自身被要求停止（`docker compose stop` 和 `docker compose down` 会先停止更新器，再停止网关）、`compose.yaml` 指向其他版本，或下一次更新开始。

手动删除或用 `docker kill` 终止的容器与被 Compose 移除的容器无法区分，因此会被恢复。

从记录来看，被中断的更新可能在其网关运行之前就已结束。因此，如果更新已进行到切换步骤，且剩下的网关在日志中说明其数据库已被更新的版本迁移，`kaeso up` 和安装脚本也会采用记录中的版本；最终仍由数据库决定。

在 `compose.yaml` 中加入防护（例如让网关依赖一个在更新期间会失败的服务）没有用。Compose 会先重新创建和删除容器，然后才启动容器，因此防护运行得太晚。

### Compose 运行器

Docker Compose 不能在更新器自己的容器中运行：重建更新器会终止它。对于修改了 `compose.yaml` 的版本，以及替换自身时，更新器通过代理创建一个容器，用该版本已验证的更新器镜像运行 `kaeso-updater compose <task>`（`runner.rs`）。该镜像带有一个固定版本的静态 Docker Compose 程序。

- 它以 `0:0` 运行，除 `DAC_OVERRIDE` 外放弃所有 capability，以便读取安装用户的 `.env` 和 `compose.override.yaml`；它带有 `no-new-privileges`、只读根文件系统、256 MiB 内存和 128 个进程的限制。
- 它以只读方式把 `KAESO_DIR` 挂载到相同路径并在那里工作，这样 `compose.yaml` 中的相对路径会解析为代理检查的宿主机路径。它像在该文件夹中运行的 `docker compose` 一样读取 `.env`，但读不到只在您的 shell 中导出的变量。如果没有设置 `KAESO_DIR`，或者它不是更新器自己的 `compose.yaml` 所在的文件夹，更新器就不会启动运行器（`install_unknown`）。
- 它只加入 `docker` 网络，使用代理的 `-allowfrom` 中列出的别名 `updater-runner`，并通过 `tcp://docker-proxy:2375` 访问 Docker。它不指定 API 版本，因此 Compose 会协商出与手动运行 `docker compose` 时相同的版本，写入的镜像标签也会一致。
- `guard.rs` 拒绝为它设置任何其他参数，并用一个标签指明它所属的更新。

更新器轮询运行器直到它退出，保留其日志的最后几行作为失败详情，然后删除它。运行超过时限的运行器会被删除，其任务失败。各任务以明确列出的服务运行 Docker Compose（`compose_cli.rs`）：

| 任务 | 运行 | 服务 |
| --- | --- | --- |
| `pull` | `pull --quiet --policy missing` | 除 `updater`、`updater-init`、`docker-proxy` 和 `docker-filter` 外的每个服务；它会拒绝未按摘要固定的镜像，因为代理不允许 Compose 查看这类镜像；它也会拒绝新网关在启动时会拒绝的网关设置（`gateway_settings.rs`），这些设置读自解析后的环境变量和 `KAESO_CONFIG` 指向的文件，因为会迁移数据库的版本一旦启动其网关就无法回退。`up` 不检查这些设置，因此回退时能启动之前的版本 |
| `stop` | `stop gateway console` | 每个网关副本和控制台 |
| `up` | 先 `up --detach --wait --wait-timeout 600`，再 `up --detach --no-deps --wait --wait-timeout 600` | 先是与 `pull` 相同但不含 `caddy` 和 `caddy-init` 的服务，然后是这两个：Compose 会先删除所有要替换的容器，再启动第一个新容器；如果一起处理，在新网关完成迁移之前 Caddy 都不会运行 |
| `replace` | `up --detach --no-deps --wait` | 除网关和控制台外每个使用 Kaeso 镜像的服务，例如更新器。只有新版本中的 Caddy 不同时才包含 `caddy` 和 `caddy-init` |

`replace` 不包含网关和控制台，因为它们已经在运行：切换它们的更新是自己创建的容器，标签中仍是旧的配置哈希，所以之后在实例文件夹中运行 `docker compose up -d --wait` 时会把它们重建一次。由其他版本的 Docker Compose 创建的容器也可能带有不同的配置哈希，因此第一次 `up` 可能会重建定义没有变化的服务。

`replace` 通过控制台镜像的标签 `app.kaeso.caddy` 比较 Caddy：它是 Caddy、其基础镜像以及 `kaeso-edge` 配置的校验和（`scripts/caddy-sources.mjs`）。Alpine 软件包没有固定版本，因此仅证书更新不会改变它。如果正在运行的容器带有与新镜像相同的标签，Caddy 就继续使用先前版本的镜像运行。缺少标签或 Caddy 不健康时，则会替换它。之后手动运行 `docker compose up -d --wait` 时，它会切换到 `compose.yaml` 中指定的镜像。

更新器只通过 `http://docker-proxy:2375/` 访问 Docker，`compose.yaml` 中的允许列表列出了它和运行器用到的每个路径，适用于 1.44 及以上的任何 API 版本：

- `HEAD` 可以访问 `/_ping`。
- `GET` 可以访问版本、容器列表、按短 ID 或完整 ID 指定的容器、按完整 ID 指定的容器日志、按 ID 或固定了摘要的名称指定的镜像，以及网络和卷的列表或按名称指定的网络和卷。
- `POST` 可以访问 `images/create`、为按摘要指定的 Kaeso 镜像打标签、`containers/create`、按完整 ID 启动、停止和重命名容器，以及 `networks/create` 和 `volumes/create`。
- `PUT` 可以访问按完整 ID 指定的容器的 `archive`，Compose 用它把 `configs` 复制进容器。
- `DELETE` 按完整 ID 删除容器。

代理还只允许来自 `KAESO_DIR`（即 `.env` 中写明的实例文件夹）的绑定挂载，并拒绝 `VolumesFrom`。未设置 `KAESO_DIR` 时代理不会启动，因为空值会允许所有绑定挂载。

代理只通过 `docker-filter` 访问 Docker，它以 `kaeso-updater docker-filter` 运行更新器镜像（`docker_filter.rs`）。只有它挂载 Docker 套接字，它没有网络，并在 `docker_filter` 卷中为代理提供一个套接字。它读取代理读不到的内容，即每个调用的请求体和查询参数，并应用 `guard.rs` 中的限制，无论调用来自谁：

- 新容器必须按摘要指定镜像，`ghcr.io/logicplanes` 下的镜像必须是 Kaeso 的三个镜像之一。它不能是特权容器，不能添加 Docker 默认集合之外的 capability，不能映射设备，也不能共享宿主机或其他容器的 PID、IPC、UTS 或网络命名空间。
- 它不能放宽 `SecurityOpt`、`MaskedPaths` 或 `ReadonlyPaths`，不能沿用其他容器的卷，也不能选择运行时、卷驱动或 cgroup 父级。Docker 在 `HostConfig` 之外读取的字段以及过滤器不认识的字段都必须为空。
- 绑定挂载必须来自 `KAESO_DIR`，只有其中的 `compose.yaml` 可以写，只读的绑定挂载必须连同其下各层都只读。卷挂载不能带驱动选项，也不能指定子路径。
- 以 `updater-runner` 名称或别名加入的容器必须通过 compose 运行器自身的检查。
- 拉取必须按摘要指定镜像；打标签只能为按摘要拉取的 Kaeso 镜像在其自身名称下加上版本号。
- `networks/create` 只接受不带选项的 bridge 驱动，且只接受 `edge` 网络的网段 `EDGE_SUBNET`：Docker 不会将指定的网段与主机的路由比对，覆盖服务器自身网段的网络会接管其流量。`volumes/create` 只接受不带选项的 local 驱动。
- 容器只能加入本实例的网络，或者加入本实例已加入但不归它所有的网络（例如为反向代理手动创建的网络），且只能与本实例的容器并存于该网络中。在这样的网络上，容器必须使用本实例的名称 `<project>-…`，并且只能使用本实例容器在该网络上已有的别名、地址和其他设置，因为 Docker 会在容器加入的每个网络上解析它的名称和别名。重命名时，这样的网络上的容器仍须保持本实例的名称。
- 查看、读取日志、启动、停止、重命名和删除只作用于本实例的容器及其 compose 运行器，绝不作用于其他栈的容器：它们的环境变量中有该栈的密钥。
- `PUT archive` 只复制进未运行的容器，启动容器会等到复制完成。
- 其他调用一律拒绝；Docker 可能以不同方式读取的请求体也会被拒绝：大小写不同、重复出现或包含 ASCII 以外字符的字段名。

被拒绝的调用会收到 Docker 错误格式的 `403`，过滤器会记录日志。查看本实例的容器仍会显示其环境变量，因此更新器可以读取本实例的密码。因此更新器仍需主动开启。修改 `compose.yaml` 的版本可以在过滤器的限制内随意配置实例，所以应用文件时信任的是该版本的签名。

`docker-proxy` 和 `docker-filter` 都无法通过代理重建，因此当这两个服务之一、`docker_filter` 卷或 `docker` 网络发生变化时，`scripts/release-manifest.mjs` 会把该版本标记为需要手动操作。仅更新器镜像的新标签不算变化，两者的启动顺序也不算，因为它不属于容器本身。因此 `docker-filter` 保持安装程序最后启动的版本。

`guard.rs` 会在每个请求体发出前检查它。新容器必须沿用被替换容器的名称，以及每个可能放宽容器权限的 `HostConfig` 字段。这些字段涵盖：

- 特权和 capabilities
- 设备、命名空间和网络
- 挂载、`ReadonlyRootfs`、`Tmpfs`、`MaskedPaths` 和 `ReadonlyPaths`
- 发布的端口和名称解析（`ExtraHosts`、`Dns`、`Links`）
- `GroupAdd` 和 `CgroupParent`
- 资源限制（`Memory`、`PidsLimit`、`Ulimits`）
- `Init` 和 `LogConfig`

拉取必须按摘要指定 Kaeso 的镜像，compose 运行器必须恰好使用上述设置。这些检查用于拦截更新器自身的错误；即使有人控制了更新器，`docker-filter` 也会坚持上述限制。

### 更新器检查的内容

除非以下各项全部成立，否则 `verify.rs` 会拒绝更新：

- 更新器支持该版本的 `updater_protocol`。
- 对于修改了 `compose.yaml` 的版本，本地文件是当前运行版本自带的文件，其哈希值由该版本已验证的 `release.json` 指明，并且 `KAESO_DIR` 是该文件所在的文件夹。
- 它能根据自身容器的标签找到所属 Compose 项目的网关和控制台容器，并且没有以前更新留下的 `…-previous` 容器。
- 当前运行版本（来自网关镜像的 `org.opencontainers.image.version`）比该版本旧，且该版本不是新的主版本。
- `manual` 和 `manual_since` 都没有要求在当前运行版本之后进行手动操作。
- 一旦 `crates/kaeso-update/data/release-keys.txt` 列出了密钥，版本中的 `release.json.sig` 必须包含列出的每个密钥对 `release.json` 字节的有效签名，例如同一密钥 ID 下的 Ed25519 和 ML-DSA-87（[为版本签名](../releasing.md#为版本签名)）。GitHub 的证明使用经典密钥签名，因此面对量子计算机时仍然成立的是这一项。列表为空时，不需要签名文件。
- 每份证明都由 `api.github.com/repos/logicplanes/kaeso/attestations/sha256:…` 列出，并从列表给出的地址获取（`source.rs`）；它们都是 Sigstore bundle，并由 [sigstore-rs](https://github.com/sigstore/sigstore-rs) 根据 `data/trusted_root.json` 中的信任根验证。这涵盖到 Fulcio 的证书链、SCT、DSSE 签名和透明日志条目。
- 证书指明 `https://github.com/logicplanes/kaeso/.github/workflows/release.yml@refs/heads/prod`，由 `https://token.actions.githubusercontent.com` 签发。
- 日志的签名条目时间戳能用 Rekor 密钥验证，这一步由更新器自己完成。没有签名条目时间戳的 bundle（Rekor v2 就是这样写的）会被拒绝，并附上说明这一点的消息。
- 每个 Fulcio 证书颁发机构、CT 日志和 Rekor 密钥只在信任根中的 `validFor` 范围内、以条目的集成时间为准生效。
- in-toto 声明是针对主体名称和摘要的 SLSA provenance v1，来自该工作流和 `release.json` 指明的提交。对镜像而言，主体是按摘要从 `ghcr.io` 获取的镜像索引。

## 边缘

Caddy 从 `maintenance` 卷读取维护标志。标志存在时，每个请求都会立即得到维护应答；否则，网关或控制台返回 `502`、`503` 或 `504` 时才会得到它。

`/kaeso-maintenance.json` 提供该标志，例如 `{"state":"updating","step":"migrating"}`，这样页面能说出当前步骤。该页面内联在 `compose.yaml` 中，其内容安全策略按哈希只允许它自己的样式和脚本。`crates/kaeso-server/tests/server/edge.rs` 检查 JSON 应答与 `ApiError` 和 `kaeso_codecs::dispatch::encode_error` 生成的内容一致，并检查哈希匹配。

## 测试

| 位置 | 内容 |
| --- | --- |
| `crates/kaeso-update` | 版本标签、通道、包含主版本、手动步骤、预发布和所需协议的计划、清单和协议 |
| `crates/kaeso-server/tests/server/updates.rs` | 网关对接模拟的 GitHub 和更新器：条件请求、退避及其一小时上限、清单、权限、审计日志、单一更新锁以及每种结束方式 |
| `crates/kaeso-updater/tests/verify.rs` | Kaeso 0.1.0 的真实证明能通过验证；换成其他镜像、提交、工作流、签名或日志条目则不能 |
| `crates/kaeso-updater/src/guard.rs` | 在会放宽权限的 `HostConfig` 字段上与被替换容器不同的容器、其他名称和其他镜像都会被拒绝，设置更宽的 compose 运行器也会被拒绝 |
| `crates/kaeso-updater/tests/docker_filter.rs` | 针对模拟 Docker API 的过滤器：更新发出的每个调用都原样通过，每个更宽的容器、拉取、网络、卷和复制都在 Docker 看到之前被拒绝，日志以流的方式传递 |
| `crates/kaeso-updater/src/compose_cli.rs` | 每个任务对接模拟程序时的 Docker Compose 命令，以及被拒绝的未固定摘要的镜像 |
| `crates/kaeso-updater/tests/compose_cli.rs` | 最后一步替换哪些服务：只有在运行的 Caddy 不同或无法比较时才替换它 |
| `crates/kaeso-updater/tests/engine.rs`、`server.rs` | 更新器对接模拟的 Docker API 和模拟的 compose 运行器：完整更新、应用新的 `compose.yaml`、每种拒绝、回滚、永不结束的运行器、每一步的重启、自我替换、状态文件和 API |
| `crates/kaeso-updater/tests/beside.rs` | 两个网关并行时的切换：旧网关何时交接、有多长时间、新网关失败、多个副本以及中途重启 |
| `scripts/release-manifest.test.mjs` | 清单、固定版本的 `compose.yaml`、修改过的 `docker-proxy` 或 `docker-filter`、`manual_since`、最新的迁移和提交 |
| `scripts/side-by-side.test.mjs` | 部分版本失败后 `runs_beside` 指明哪个版本，以及所打开的页面确为控制台的页面；脚本本身需要 Docker，在发布工作流中运行 |
| `scripts/caddy-sources.test.mjs` | Caddy 的校验和随其源代码和系统而变化，仅控制台变化时保持不变 |
| `e2e/install` | 启用了 updater profile 的实例、代理及其允许列表、通过代理应用修改过的 `compose.yaml` 并拒绝该版本所拒绝的网关设置的 compose 运行器、被拒绝的实例目录之外的绑定挂载、被 `docker-filter` 拒绝的超出 Kaeso 服务所需的容器和使用其他网段的网络、在与代理共享的网络上替换控制台并拒绝本实例在该网络上没有的名称和网络，以及 Kaeso 不可用时 Caddy 以各种格式给出的应答 |
| `apps/console` | 各种状态下的更新页面，以及三种语言的更新中页面 |

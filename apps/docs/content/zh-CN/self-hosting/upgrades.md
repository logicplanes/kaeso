---
title: 升级
description: 选择 Kaeso 是自行安装新版本还是等您决定，了解何时需要手动更新，以及更新期间会发生什么。
order: 11
---

让实例始终运行最新版本。安装脚本会开启[更新器](#更新器)，有了它，新版本会在[更新窗口](#更新窗口)内自行安装；如果您[选择手动更新](#更新的安装方式)，则只在您点击**立即更新**时安装。只有当某个版本等待您处理时，才需要手动更新。每个版本为 Kaeso 的所有组成部分使用同一个版本号，遵循语义化版本规范，其 `compose.yaml` 把每个镜像固定到版本和摘要。

## 新版本

网关每 5 分钟在 `update.kaeso.app` 上检查一次新版本，失败后 15 分钟再试。如果更新源要求等待更久，网关最多等待一小时。请求不包含任何关于您实例的信息，连版本号也不包含：它只带有 `User-Agent: kaeso-gateway`。版本列表没有变化时，只会得到一个简短的 `304` 应答。实例管理员同意后，每天会有一次检查之后紧接着发送匿名[使用报告](usage-report.md)。检查之后，网关还会请求[来自 Kaeso 的公告](announcements.md)，除非公告已关闭；该请求同样不透露任何信息。

实例管理员在**设置** › **实例** › **更新**中查看结果。该页面首先显示正在运行的版本、它是否为最新，以及网关上次检查的时间。有新版本时，它会显示该版本带来的内容和安装时间，以及其间所有版本的说明。**立即检查**会马上检查新版本，**立即更新**会安装更新器能接手的最新版本，两种方式下都可使用。

**立即检查**和 Platform API 的 `instance/updates/check` 会马上检查，即使检查已关闭或更新源要求网关等待。它们每分钟最多向更新源请求一次。每个新版本发布时，实例管理员都会收到一封邮件，写明它何时安装，除非他们已将其关闭（[选择接收的邮件](../console/account.md#选择接收的邮件)）。**更新**旁的**新**标记表示有版本在等待您处理：手动更新时是每个新版本，两种方式下都包括新的主版本。Kaeso 不会为新版本显示横幅。

| 设置 | 默认值 | 作用 |
| --- | --- | --- |
| **也包括预发布版本** | 关闭 | 还会提供候选版本。运行预发布版本的实例会收到其后的稳定版本。 |
| **更新的安装方式** | **自动** | 选择**手动**后，在实例管理员点击**立即更新**之前不会安装任何内容（[更新的安装方式](#更新的安装方式)）。 |
| **更新窗口** | **每天** 03:00 | 自动更新时，新版本自行安装的时间（[更新窗口](#更新窗口)）。 |

在新实例上，**也包括预发布版本**和**更新的安装方式**的初始值来自 `KAESO_UPDATES_CHANNEL` 和 `KAESO_UPDATES_MODE`（[配置](configuration.md#更新)）。之后由实例管理员在该页面上修改这些设置，实例审计日志会记录每次修改。只有 `KAESO_UPDATES_CHECK` 能让网关停止检查，适用于无法联网的实例。

如需通过 Prometheus 监控实例，`/metrics` 提供 `kaeso_update_available`（[指标](monitoring.md#指标)）：实例渠道上有更新的版本时为 1，`version` 为该版本；实例已是最新时为 0，`version` 为正在运行的版本；`KAESO_UPDATES_CHECK` 关闭时没有该序列。可在 `kaeso_update_available == 1` 时告警。检查后只有执行检查的网关会刷新它，因此有多个网关时请对它们取 `max()`。

### 无法联网的实例

在首次启动前，在 `compose.override.yaml` 中关闭网关的出站检查：

```yaml title="compose.override.yaml"
services:
  gateway:
    environment:
      KAESO_UPDATES_CHECK: "false"
      KAESO_KPMR_SYNC: "false"
```

之后网关使用版本内置的模型数据，**更新**页面显示正在运行的版本，您需要手动更新。如果您维护一个与 `update.kaeso.app` 或 GitHub Releases API 响应方式相同的镜像站点，也可以把 `KAESO_UPDATES_RELEASES_URL` 指向它；KPMR 目录的镜像则填入 `KAESO_KPMR_URL`（[KPMR](../kpmr/sync.md#无法访问互联网时)）。

## 更新器

更新器是 `compose.yaml` 中的可选服务，带有自己的 Docker 套接字代理。它是 Kaeso 中唯一与 Docker 通信的部分，也是它安装新版本，无论是自行安装还是通过**立即更新**。安装脚本会开启它，手动安装则在 `.env` 中开启它。

### 开启更新器

更新器需要 Docker Engine 25 或更高版本。除非您传入 `--no-updater`，安装脚本会开启它，并在以后运行时保留这一选择。要为未开启更新器的实例开启它，请在实例文件夹中带 `--updater` 再次运行安装脚本：

```bash
curl -fsSL https://kaeso.app/install.sh | sh -s -- --updater
```

要关闭它，请改用 `--no-updater` 运行安装脚本。脚本会删除更新器的容器，此后 Kaeso 只能[手动更新](#手动更新)。

如需手动开启：

1. 在实例文件夹中，为网关和更新器设置共享令牌，开启 `updater` profile（配置集），并写明实例文件夹：

```bash
echo "KAESO_UPDATER_TOKEN=$(openssl rand -hex 32)" >> .env
echo "COMPOSE_PROFILES=updater" >> .env
echo "KAESO_DIR=$PWD" >> .env
docker compose up -d --wait
```

2. 现在新版本会在[更新窗口](#更新窗口)内自行安装，手动更新时则通过**立即更新**安装。**设置** › **实例** › **更新**会显示下一个窗口何时开始。

更新器未安装、没有响应或对某个版本来说太旧时，页面会给出提示。Docker 套接字不在 `/var/run/docker.sock` 时（例如 rootless Docker），请在 `.env` 中设置 `DOCKER_SOCKET`。如果 `docker-proxy` 无法启动，且其日志要求设置 `KAESO_DIR`，请按第 1 步添加。

如果不想把令牌放在 `.env` 中，可以把它写进一个文件，作为 [Compose secret](https://docs.docker.com/compose/how-tos/use-secrets/) 交给两个服务。两者都读取 `KAESO_UPDATER_TOKEN_FILE`：

```yaml title="compose.override.yaml"
services:
  gateway:
    environment:
      KAESO_UPDATER_TOKEN_FILE: /run/secrets/updater_token
    secrets: [updater_token]
  updater:
    environment:
      KAESO_UPDATER_TOKEN_FILE: /run/secrets/updater_token
    secrets: [updater_token]
secrets:
  updater_token:
    file: ./updater-token
```

### 更新器会安装哪些版本

版本满足以下所有条件时，更新器会在更新窗口内或通过**立即更新**安装它。否则，该版本会等待您处理：控制台会显示其发布说明，以及更新到该版本的安装脚本命令。

- 它不是新的主版本。需要手动步骤的迁移总会随新的主版本发布，因此主版本会等您读完它的发布说明。
- 途经的版本中没有需要手动步骤的版本。当某个版本修改了 `docker-proxy`、`docker-filter` 或它们的网络，或维护者如此标记时，就需要手动步骤。
- 它带有 `release.json`，即更新器读取的已签名清单。
- 更新器足够新。如果不够新，安装脚本的命令会把它更新一次。

> [!NOTE]
> 早于 {{version}} 且控制台提示使用安装脚本的实例，其更新器对较新的版本来说太旧。请在实例文件夹中运行一次安装脚本，之后更新器就能再次安装新版本：

```bash
curl -fsSL https://kaeso.app/install.sh | sh -s -- --update --version {{version}}
```

大多数版本只修改 `compose.yaml` 中的镜像版本。修改更多内容的版本，例如新增设置或服务，在另外两个条件也满足时同样可以这样安装：

- 实例的 `compose.yaml` 就是当前运行版本自带的文件。请把自己的修改放在 `compose.override.yaml` 中。
- `compose.override.yaml` 中的每个镜像都按摘要固定，例如 `postgres:18.6-alpine@sha256:…`。

### 更新的安装方式

在**设置** › **实例** › **更新**中，**更新的安装方式**可在两种方式中选择：

- **自动**（默认）：新版本会在[更新窗口](#更新窗口)内自行安装。
- **手动**：在实例管理员点击**立即更新**之前，不会安装任何内容。**更新**旁的**新**标记会显示每个新版本，相关邮件会说明请在更新页面安装。

**立即更新**在两种方式下都可使用。它会请您确认；如果您上次登录已有一段时间，Kaeso 会先请您重新登录。之后页面会跟进每个步骤，[直到 Kaeso 恢复运行](#更新的过程)。

选择**自动**，以及在自动更新时修改**也包括预发布版本**、更新窗口或实例时区，需要 `instance.updates.apply` 并在过去 15 分钟内登录过。选择**手动**以及在手动更新时修改设置，只需要 `instance.updates.manage`（[权限](../concepts/rights.md)）。在新实例上，这一方式的初始值来自 `KAESO_UPDATES_MODE`。

### 更新窗口

自动更新时，新版本会在更新窗口内安装：**每天**或一周中的某一天，在某个整点；初始为**每天** 03:00。请在**设置** › **实例** › **更新**中修改它，这需要在过去 15 分钟内登录过。该整点按实例的时区计算（在**常规**中设置），并考虑夏令时。窗口持续一小时；有版本等待该窗口时，页面会显示它何时安装。

在窗口内，如果网关在过去一小时内没有检查过新版本，会先检查一次。然后它更新到更新器会安装的最新版本。新的主版本或需要手动步骤的版本会等待您处理。上一次更新以**已回退**、**回退失败**或**需要处理**结束的版本，窗口会跳过它并安装下一个版本。

在更新开始之前，只要窗口仍然开着，网关每分钟都会重试，因此无法获取版本列表或更新器尚未就绪只会推迟更新。窗口关闭时仍未开始更新，或网关在窗口期间未运行，该窗口都会错过，以下一个窗口为准。历史记录和审计日志会把每次自动更新记录为无人发起。

要在窗口之外安装某个版本，例如在找到原因后安装被跳过的版本，请点击**立即更新**，或在脚本中调用 Platform API 的 `POST /platform/v1/instance/updates/apply`。它需要 `instance.updates.apply` 和近期登录（[权限](../concepts/rights.md)），并安装更新器会安装的最新版本。

### 更新的过程

一次更新约需一分钟；如果旧网关还有未结束的请求要完成，最多会再延长 10 分钟。更新进行时**设置** › **实例** › **更新**会跟进每个步骤，离开页面后再回来也是如此：

1. **检查版本签名。** 更新器检查该版本和每个镜像是否由 Kaeso 的发布工作流构建。任何一项检查失败，都不会安装任何内容，Kaeso 继续运行。GitHub 每小时应答来自同一地址的 60 次请求，而检查大约需要 5 次。如果同一地址后面的其他程序已经用完这些次数，更新会以**未安装**结束，并说明 GitHub 何时恢复应答；请在那之后再更新。自动更新会在下一个更新窗口重试。
2. **下载镜像。** 拉取新的网关、控制台和更新器镜像。如果该版本修改了 `compose.yaml`，更新器会写入新文件、保留旧文件，并让 Docker Compose 拉取该版本的其他镜像。在此之前，它会检查新网关是否接受本安装在 `.env`、`compose.override.yaml` 和 `KAESO_CONFIG` 指向的文件中的设置。如果新网关会在启动时拒绝某项设置，或更新器无法从安装目录读取该文件，更新就在这里停止并写出原因，放回旧的 `compose.yaml`，以**未安装**结束。
3. **切换到新版本。** 先替换控制台，再替换网关，新容器使用新镜像并沿用原有设置。如果该版本修改了 `compose.yaml`，则改由 Docker Compose 停止两者，再启动新文件中的每个服务，最后启动 Caddy。在此之前由 Caddy 代为响应（[Kaeso 更新期间](#kaeso-更新期间)）。
4. **迁移数据库。** 新网关启动时迁移数据库。更新器最多给它 10 分钟变为健康。
5. **恢复在线。** 更新器把新版本号写入 `compose.yaml`，这样之后运行 `docker compose up -d --wait` 会启动相同的镜像。

大多数更新期间，请求会一直正常处理。新网关与旧网关并行启动。新网关变为健康后，旧网关不再接受新请求，并在最多 10 分钟内完成尚未结束的请求，包括流和实时会话；页面会显示这一点。如果新网关无法启动，旧网关从未停止。只有控制台会有几秒钟无法访问。

以下情况会先停止旧网关：该版本修改了 `compose.yaml`，或把数据库迁移为您当前版本无法使用的形式；网关在服务器上发布了端口，或使用固定地址。每个版本都会与之前的三个版本并行试运行，因此从更早的版本更新且需要迁移数据库时，也会先停止旧网关。它未结束的请求有 30 秒时间，在新网关运行之前由 Caddy 代为响应。

更新成功后，更新器会替换自己，以及其他所有使用 Kaeso 镜像的服务。替换 Caddy 会让 Kaeso 的端口关闭几秒钟，并中断正在进行的流，因此如果新版本既没有更换 Caddy，也没有修改 `compose.yaml`，更新器会让它继续运行。此时 Caddy 仍使用先前版本的镜像，直到下次运行 `docker compose up -d --wait` 或 `kaeso up`，或者某个版本更换了它。新的更新器会报告更新的结果。同一时间只运行一个更新，实例审计日志会记录每次更新。

[更新](../development/architecture/updates.md)介绍了更新器如何验证版本和切换容器。

### 更新期间手动运行 Docker Compose

更新运行时，请勿在实例文件夹中运行 `docker compose up`。Docker Compose 不知道更新正在进行，会撤销其中的一部分。要启动 Kaeso，请再次运行安装脚本；对于[本地安装](../cli/local.md)，请运行 `kaeso up`。两者都会等待更新器完成。

如果已经运行了该命令，更新器会恢复它的新容器，最多三次，然后继续更新。Docker 可能在一分多钟后、更新已经结束时才移除新网关。更新器会在两分多钟内留意这种情况并重新启动它；在它运行之前，Kaeso 不会响应。如果您在此期间停止 Kaeso，它会保持停止；但手动删除或用 `docker kill` 终止的容器会被恢复。如果之后 Kaeso 不完整，请再次运行安装脚本或 `kaeso up`。它们会清理留下的容器，并启动缺少的服务。如果新版本已迁移数据库，则继续使用该版本。数据会保留。

### 结果

每次更新都会以五种结果之一结束，取决于它停在哪一步：

```mermaid
flowchart TD
  accTitle: 更新如何结束
  accDescr: 更新器检查签名并下载镜像。这一阶段失败时，结果为未安装，什么都不会改变。随后它切换容器，新网关迁移数据库。恢复在线后，结果为已更新。如果失败，更新器重新启动之前的版本，结果为已回退；之前的版本也无法启动时，结果为回退失败。如果新网关可能已经迁移了数据库，结果改为需要处理。
  before[检查签名，<br>然后下载]
  after[切换容器、迁移、<br>恢复在线]
  before --> after --> updated[已更新]:::accent
  before -. 失败，未做任何改动 .-> notinstalled([未安装])
  after -. 失败 .-> migrated[新网关是否可能<br>已迁移数据库？]
  migrated -. 是 .-> attention([需要处理])
  migrated -. 否 .-> restore[重新启动<br>之前的版本]
  restore --> rolled([已回退])
  restore -. 失败 .-> rfailed([回退失败])
```

页面的历史记录显示每次更新的结果：

| 结果 | 含义 |
| --- | --- |
| **已更新** | 新版本正在运行。如果结果说明更新器无法写入 `compose.yaml`，请按[手动更新](#手动更新)中的方法，下载新版本的 `compose.yaml` 覆盖它。 |
| **未安装** | 没有任何变化。 |
| **已回退** | 新版本没有启动，之前的版本重新运行。 |
| **回退失败** | 新版本没有启动，之前的版本也没有。 |
| **需要处理** | 需要有人查看。详情说明了发生了什么以及该怎么做。 |

只要能安全回退，更新器就会自动回退；如果该版本修改了 `compose.yaml`，还会放回之前的文件。如果新网关可能已经迁移了数据库后才失败，就无法回退，因为之前的网关无法在迁移后的数据库上启动。此时更新以**需要处理**结束，新网关和新控制台保留。之前的容器以 `kaeso-gateway-1-previous` 和 `kaeso-console-1-previous` 的名称保持停止状态；如果两个网关曾并行运行，更新器会停止新网关，之前的网关以该名称继续提供服务，直到重启；如果该版本修改了 `compose.yaml`，则保留新文件。请选择一种处理方式：

- 用 `docker compose logs gateway` 查明新网关无法启动的原因，修复后按[手动更新](#手动更新)中的方法下载新版本的 `compose.yaml`。
- 或者恢复备份并运行旧版本，见[降级](#降级)。

完成后用 `docker rm` 删除所有 `…-previous` 容器，或再次运行安装脚本：它会清理更新留下的容器，并启动缺少的服务；如果新版本已迁移数据库，则以新版本启动。只要还有一个存在，更新器就不会开始新的更新。

### 更新器的权限

更新器可以创建容器，因此需要 Docker，而这接近服务器上的 root。在它和 Docker 套接字之间有两个服务。`docker-proxy` 检查每个调用的方法和路径，以及绑定挂载的来源。只有 `docker-filter` 挂载套接字，它检查每个调用要求的内容。控制了 `docker-filter`，就控制了服务器。更新器的设计让它自身的能力尽可能受限：

- 它只在内部网络上响应网关，而且必须带有共享令牌。网关只向它传递一个版本号。
- 它只能通过 `docker-proxy` 访问 Docker，代理只放行更新和 Docker Compose 所需的调用。代理只允许来自 `KAESO_DIR`（即实例文件夹）的绑定挂载，因此移动该文件夹时请修改 `KAESO_DIR`。
- 在代理之后，`docker-filter` 会拒绝特权容器、添加 Docker 默认集合之外 capability 的容器、映射设备的容器以及与宿主机共享命名空间的容器。它还会拒绝以可写方式挂载实例文件夹中除 `compose.yaml` 外的任何内容、未按摘要固定的拉取，以及复制进运行中容器的操作。只有当它本可以自己创建某个容器时，它才会启动该容器或向其中复制文件。新容器只能加入本实例自己的网络，或者以本实例容器的名称、与它们并存于您手动创建的网络中；只能挂载本实例自己的命名卷，绝不能挂载带驱动选项的卷或存放过滤器套接字的卷。它只查看、启动、停止和删除本实例的容器，绝不触及其他栈的容器。如果宿主机的 Docker 默认使用 runc 或 crun 以外的运行时，请用安装程序更新。即使更新器或其运行器不遵守，这些限制依然有效。
- 对于只修改镜像的版本，它只替换自己 Compose 项目中的网关和控制台容器，使用的是它验证过的镜像。如果新容器的特权、capabilities、设备、命名空间、网络、挂载、端口、名称解析、用户组或资源限制与被替换的容器不同，它会拒绝创建。
- 对于修改了 `compose.yaml` 的版本，它在一个短暂存在的容器中运行 Docker Compose，该容器来自该版本已验证的更新器镜像。这个容器以 root 运行，只有一项 capability，即绕过文件权限检查，这是读取 `.env` 和 `compose.override.yaml` 所需的。它的文件系统只读，实例文件夹以只读方式挂载，除了 `docker-proxy` 什么也访问不到。随后 Docker Compose 会做 `docker compose up -d --wait` 会做的事：创建、重建和删除实例的服务，创建它们的网络和卷，并把配置文件复制进容器。
- 它只写入哈希值由该版本已签名的 `release.json` 指明的 `compose.yaml`，而且只覆盖当前运行版本自带的文件，或只在镜像版本上与其不同的文件。
- 除非新旧网关可以并行运行，否则所有网关都会先停止，然后才启动新的，[多个网关](scaling.md)时也是如此，这样不会有旧网关在新网关迁移数据库时继续运行。
- 它只在更新成功后替换自己，而且从不重建 `docker-proxy` 或 `docker-filter`：修改它们的版本需要手动步骤。在此之前，`docker-filter` 保持安装程序启动的版本。

更新器可以读取本实例容器的设置，包括其环境变量中的数据库密码，但读不到其他栈的。修改 `compose.yaml` 的版本可以在 `docker-filter` 的限制内设定实例配置的任何部分。信任由 Kaeso 发布工作流签名的版本，就是信任这一点。更新器应用 `compose.override.yaml` 中您自己的服务时，这些服务同样受这些限制；如果实例中的服务需要更多权限，请用安装程序更新。没有 `updater` profile（配置集）时，Kaeso 中没有任何部分能访问 Docker。

## 手动更新

新的主版本、需要手动步骤的版本，以及未开启更新器的实例，都需要手动更新。在 Kubernetes 上，Helm chart 改用 `helm upgrade` 更新（[Kubernetes](platforms/kubernetes.md#升级)）。

1. 阅读发布说明，看是否有需要您处理的事项。发布说明位于[版本页面](https://github.com/logicplanes/kaeso/releases)，以及**设置** › **实例** › **更新**中。如果使用自己的反向代理，请检查它是否转发了网关提供的每个路径，见[使用自己的反向代理](domains-and-tls.md#使用自己的反向代理)中的列表；新增路径的版本（例如 `/v1beta/` 和 `/v2/`）会在发布说明中写明。
2. [备份](backups.md) PostgreSQL，以及保存请求日志的 ClickHouse，以便在需要时[回退](#降级)。
3. 在实例文件夹中，带上 `--update` 和要更新到的版本运行安装脚本。它会下载该版本的 `compose.yaml` 和 `release.json`，只有当 `compose.yaml` 的哈希与 `release.json` 中写明的一致时，才会替换实例的 `compose.yaml`。它会把旧文件保留为 `compose.yaml.previous`，绝不会退回到更旧的版本，然后拉取镜像并启动它们。不带 `--version` 时，它会安装最新的稳定版本。如果更新器正在安装版本，安装脚本会等待其完成；安装脚本执行期间，更新器保持停止。

```bash
curl -fsSL https://kaeso.app/install.sh | sh -s -- --update --version {{version}}
```

4. 如需同时自行检查 Kaeso 发布工作流的签名，请改用以下命令代替安装脚本。把 `version` 设为要更新到的版本，然后下载、检查并启动它。这些命令会把 `compose.yaml` 和 `release.json` 下载到一个临时文件夹，并借助已登录的 [GitHub CLI](https://cli.github.com) 和 `jq` 检查：
   - `release.json` 上 Kaeso Release 工作流的签名；
   - `release.json` 写明的 `compose.yaml` 哈希，进而检查每个 Kaeso 镜像的摘要；
   - `release.json` 写明的版本号。

   只有全部通过后，它们才会把这两个文件移到实例文件夹、拉取镜像、停止更新器并启动所有服务。与安装脚本不同，这些命令不会等待更新器，因此请先在**设置** › **实例** › **更新**中确认没有正在进行的更新。`.env`、`master-keys` 和 `compose.override.yaml` 保持不变。

```bash
version={{version}}
(
  set -euo pipefail
  dir="$(mktemp -d)"
  url="https://github.com/logicplanes/kaeso/releases/download/v$version"
  curl -fsSL -o "$dir/compose.yaml" "$url/compose.yaml"
  curl -fsSL -o "$dir/release.json" "$url/release.json"
  gh attestation verify "$dir/release.json" --repo logicplanes/kaeso \
    --signer-workflow logicplanes/kaeso/.github/workflows/release.yml \
    --source-ref refs/heads/prod
  sum="$(jq -r .compose.sha256 "$dir/release.json")"
  echo "$sum  $dir/compose.yaml" | sha256sum -c -
  jq -e --arg version "$version" '.version == $version' "$dir/release.json"
  mv "$dir/compose.yaml" "$dir/release.json" .
  rmdir "$dir"
  docker compose pull
  docker compose --profile updater stop updater
  docker compose up -d --wait
)
```

这些命令会在第一条失败的命令处停下，实例保持原样。Docker 会按 `compose.yaml` 中的摘要检查拉取的每个镜像。新的网关和控制台都健康后，最后一条命令才会返回；任一不健康时命令失败。

使用较旧版本的 `compose.yaml` 时，如果期间有请求运行超过半分钟，最后一条命令可能以 `dependency docker-proxy failed to start` 结束。此时 Kaeso 本身已在新版本上运行，只是更新器尚未启动。请再次运行 `docker compose up -d --wait`。

网关启动时会迁移数据库。迁移只会向前、按顺序执行，因此可以跨版本升级。

更新器无法安装某个版本时，控制台会显示带有确切版本号的安装脚本命令。

## Kaeso 更新期间

在更新器切换版本时，或网关、控制台没有响应时，Caddy 会代为响应：

| 请求 | 响应 |
| --- | --- |
| 控制台页面 | 503，并显示一个使用浏览器语言的页面，说明正在发生什么，每 5 秒检查一次，Kaeso 恢复后自动返回 |
| `/platform/v1/*`、`/mcp`、`/mcp/*`、`/oauth/*`、`/ingest/*` 和 `/.well-known/oauth-*` | 503，带有 Platform API 的错误，类型为 `unavailable` |
| `/v1/messages`，以及带 `anthropic-version` 请求头的其他 `/v1/*`，但 `/v1/chat/completions`、`/v1/responses`、`/v1/responses/*`、`/v1/embeddings`、`/v1/decisions` 和 `/v1/systemone` 除外 | 529，带有 Anthropic 的 `overloaded_error` |
| `/v1beta` 和 `/v1beta/*`，`/v1/models/*` 下 Gemini 的方法，以及带有 `x-goog-api-key` 请求头或 `key` 查询参数且没有 `Authorization` 请求头的 `/v1/models`、`/v1/models/*` 和 `/v1/decisions` | 503，带有 Gemini 的 `UNAVAILABLE` 错误 |
| `/v1/systemone` | 529，带有 System One 的 `detail` |
| `/v2` 和 `/v2/*`，以及其他带 `xi-api-key` 请求头的请求 | 503，带有 ElevenLabs 的 `service_unavailable` 错误 |
| 其他 `/v1/*` | 503，带有 OpenAI 的 `service_unavailable_error` |

每个响应都带有 `Retry-After: 30`，OpenAI 和 Anthropic 的 SDK 重试时会遵循它。

## 降级

迁移无法撤销。网关不会在已被较新版本迁移的 PostgreSQL 数据库上启动，并会说明原因。对于已被较新版本迁移的 ClickHouse 数据库，网关能启动，但不写入请求日志，并记录 `ClickHouse migrations failed; request logs are not written`。

要回到较旧的版本：

1. 按照[恢复 PostgreSQL](backups.md#恢复-postgresql)，把升级前的 PostgreSQL 备份恢复到空数据库中，并让网关保持停止。该备份之后的一切都会丢失（[恢复会改变什么](backups.md#恢复会改变什么)）。
2. 如果较新的版本迁移过 ClickHouse，也要[重置 ClickHouse](backups.md#重置-clickhouse)。
3. 下载较旧版本的 `compose.yaml`，并用 `docker compose up -d --wait` 启动。
4. 较旧的版本运行后，请[选择**手动**](#更新的安装方式)。恢复的设置可能重新启用自动更新，那样下一个更新窗口会安装最新版本。

如果两个版本之间没有迁移，只需第 3 步和第 4 步。安装脚本和 `kaeso up` 发现较旧的 `compose.yaml` 与较新的网关并存时，会查询数据库：数据仍适用于较旧版本时启动该版本，否则继续使用较新版本。

较旧版本不认识的设置必须先移除，因为[配置文件](configuration.md#网关读取设置的方式)中有未知设置时它不会启动。从 0.11.2 回到 0.11.1 时，请移除其中的 `idle_timeout`，并在控制台中移除项目设置的每个**音频缓存读取价格**：设有该价格时，0.11.1 无法加载该项目的模型。

0.11.2 之后的版本会略过较新版本存储的、它们不认识的字段，并在有人修改其余内容时保留它，因此下次升级后它会再次生效。如果别名的路由中有它们不认识的规则或步骤，该别名在升级之前会拒绝请求（即使它与某个模型同名），它使用的模型也无法移除。0.11.4 之后的版本会在控制台中将其列为**需要较新的 Kaeso**，您可以在那里删除它。如果项目的防护规则中有它们不认识的检测器，该项目也会拒绝请求，因为两者都无法只应用一部分。要求超出其认知的预置密钥无法领取，带有这类评分器的评估会等待。

## 升级到 0.9.0

启用了更新器时，这个版本需要手动安装一次。它新增了 `docker-filter`，而更新器从不重建这个服务（[更新器的权限](#更新器的权限)），因此更新器会等待，控制台会显示安装器的命令。请在实例文件夹中运行：

```bash
curl -fsSL https://kaeso.app/install.sh | sh -s -- --update --version 0.9.0
```

如果要直接升级到更新的版本，请改为填写那个版本号，并在本页和发布说明中查看其间每个版本的变化。

- **变化。** 由 `docker-filter` 代替 `docker-proxy` 挂载 Docker 的套接字，`docker-proxy` 现在只能通过它访问 Docker。它会拒绝任何 Kaeso 服务都不需要的内容：特权容器、超出 Docker 默认集合的 capability、主机的设备和命名空间、除 `compose.yaml` 之外实例文件夹的可写挂载、未按摘要固定的拉取、使用 `EDGE_SUBNET` 以外网段的新网络，以及对其他栈容器的任何调用。
- **Capability。** `caddy-init`、`updater-init` 和 compose 运行器改用 `DAC_OVERRIDE`，不再使用 `DAC_READ_SEARCH`，后者可以通过句柄打开主机上的文件。
- **您自己的服务。** `compose.override.yaml` 中需要超出这些限制的服务，更新器将无法再应用。请用安装器更新这样的实例。更新器会让 Kaeso 留在您手动创建的网络中（例如与代理共享的网络），但不会加入还没有任何 Kaeso 服务的网络：添加这样的网络后，请自己运行一次 `docker compose up -d --wait`。
- **未启用更新器时**，一切照旧：按往常方式更新（[手动更新](#手动更新)）。

## 升级到 0.8.0

从此版本起，MCP 工具的旧名称不再有效。请按[工具列表](../api/mcp.md#工具)中的现用名称更新脚本和客户端的允许列表，例如 Claude Code 的 `permissions.allow`。例如，将 `get_orgs_org_projects_project_logs` 改为 `get_project_logs`。

### 自动或手动更新

实例管理员可以再次选择新版本的安装方式，位于**设置** › **实例** › **更新** › **更新的安装方式**（[更新的安装方式](#更新的安装方式)）：

- **自动**仍是默认方式，在更新窗口内自行更新的实例不受影响。
- **手动**重新回归：在实例管理员点击**立即更新**之前不会安装任何内容，该按钮会显示版本、其说明和确认步骤。**立即检查**会马上检查新版本。
- **以前手动安装更新的实例**在 Kaeso 不再提供这一选择时已改为自动更新，并会保持自动。若希望这样的实例再次等待您处理，请在升级后选择**手动**。
- **设置。** `KAESO_UPDATES_MODE` 和 `updates.mode` 再次接受 `automatic` 或 `manual`，不再发出警告，并决定新实例如何接收更新；默认值为 `automatic`。0.7.8 到 0.8.0 版本会跳过任何取值；现在其他任何取值都会让网关在启动时停止，通过更新器更新时结果为**未安装**，因此请在升级前检查该值。
- **Platform API。** `PATCH /platform/v1/instance/updates/settings` 再次接受 `mode: manual`，`GET /platform/v1/instance/updates` 会报告当前方式。手动更新时 `next_auto_update_at` 为 `null`。
- **权限。** 选择自动更新，以及在自动更新时修改发布渠道、更新窗口或时区，需要 `instance.updates.apply` 和近期登录。选择手动更新以及在手动更新时修改设置，只需要 `instance.updates.manage`。

## 网关的命令是 `kaeso-instance`

网关镜像中的命令是 `kaeso-instance`，位于 `/usr/local/bin/kaeso-instance`。您在其容器中运行的命令都以它开头：

```bash
docker compose exec gateway kaeso-instance setup-link
```

这是唯一的名称。早先的名称 `kaeso-gateway` 和 `kaeso` 已从镜像中移除，不再有任何响应。镜像本身仍叫 `ghcr.io/logicplanes/kaeso-gateway`，`gateway` 服务、它的容器和 Kubernetes Deployment 的名称也不变。

- **无需改动**：Kaeso 的 `compose.yaml`、Helm chart、各平台模板和更新器，更新回退到上一个版本时也一样。它们启动的是镜像自带的命令。
- **您自己的脚本**、cron 任务和运维手册若在网关容器中运行 `kaeso-gateway` 或 `kaeso`，将不再可用。请在升级时改为 `kaeso-instance`。
- **您自己的健康检查或入口点**若写了 `/usr/local/bin/kaeso-gateway` 或 `/usr/local/bin/kaeso`，例如在 `compose.override.yaml` 或任务定义中，在新镜像上会失败。请在升级的同一步改为 `/usr/local/bin/kaeso-instance`，或者删除它，改用镜像自带的检查。
- **有一个命令换了位置。**`instance admin-sso` 现在是 `kaeso-instance sso instance-admins`。
- **较旧的版本**有 `kaeso-gateway`，或只有 `kaeso`。请在这些页面所示的命令中使用该名称。

## 升级到 0.7.5

> [!IMPORTANT]
> **升级前**，请检查四件事：不通过 Kaeso 的 Compose 包或 Helm chart 运行的网关需要一个用量暂存区文件夹；您自己的反向代理必须放行 WebSocket 升级并以不缓冲的方式传输 `/platform/`；不在 UTC 时区的实例上的预算会改为按其时区计算；允许的网络现在也约束智能体和 MCP 门户登录，列表不包含网页版 Claude 的地址时，它将无法使用。

安装实例的变化：

- **用量暂存区。** 每个网关会在 `/var/lib/kaeso/spool` 中记录尚未写入 PostgreSQL 的用量，因此网关停止时 PostgreSQL 无法接收的用量，以及被终止或内存耗尽的网关的用量都会暂存在那里，下一个启动的网关会将其计入一次（见[用量暂存区](configuration.md#用量暂存区)）。网关突然终止时，尚未同步到磁盘的用量可能会丢失。暂存区设为 `off` 时，上次成功写入 PostgreSQL 以来的所有用量都可能丢失。Compose 包、Coolify、Dokploy 和 CapRover 将其放在新的卷 `kaeso_gateway_spool` 上，Helm chart 放在 pod 自己的文件夹中，其他平台模板将其设为 `off`。以其他方式运行的网关会把暂存数据写入自己的容器，而新容器不会保留它：请在该路径挂载一个卷，或将 `KAESO_USAGE_SPOOL_DIR` 设为 `off`。
- **您自己的反向代理。** 位于 `/v1/realtime` 的 OpenAI Realtime API 是 WebSocket，请求日志通过 `/platform/` 下的事件流显示运行中的请求。请在 `/v1/` 上放行 WebSocket 升级，并关闭您转发给网关的每个路径的响应缓冲（见[使用自己的反向代理](domains-and-tls.md#使用自己的反向代理)）。Compose 包中的 Caddy 两者都已做到。
- **按时区计算的预算。** 每小时、每日、每周和每月预算按组织的时区计算；在管理员选择其他时区之前，使用实例的时区（见[窗口](../console/limits-and-budgets.md#窗口)）。实例时区为 UTC 时没有任何变化。否则，现有的每日和每月预算现在在该时区的午夜和每月 1 日重置，而不是按 UTC。
- **PostgreSQL 故障切换。** 连接池中通往已消失服务器的连接（例如故障切换之后）不再让控制台请求得到 503：网关在使用每个连接前最多检查 2 秒，并更换在它之前打开的连接，连接也会在 30 分钟后更换。网关也不再保留通往以备库身份重新上线的旧主库的连接。对会故障切换的 PostgreSQL，请开启新设置 `KAESO_POSTGRES_TCP_KEEPALIVE` 和 `KAESO_POSTGRES_TCP_USER_TIMEOUT`，这样服务器中途消失的语句会在 30 秒后失败，而不是一直等待。这两项会让每条语句多花一些时间，默认关闭（见[多个网关](scaling.md#postgresql-故障切换时)）。
- **防护规则检查所有带文本的请求。** 项目的请求防护规则现在还会检查嵌入、重排序、决策、图像、视频、语音、音效和音乐的提示词、Token 计数以及批处理文件（见 [Kaeso 检查哪些请求](../console/guardrails.md#kaeso-检查哪些请求)）。防护规则服务会收到这些请求，可通过新字段 `endpoint` 区分它们，这些请求会等待它的回答。
- **批处理与防护规则。** 带有回复防护规则的项目不能再上传批处理文件或创建批处理。在带有请求防护规则的项目中，批处理只接受上传时经过这些规则检查的文件，因此请重新上传升级前的文件（见[批处理](../api/batches.md#kaeso-检查什么)）。
- **网关的命令**此后已改为 `kaeso-instance`，这是唯一的名称（见[网关的命令](#网关的命令是-kaeso-instance)）。
- **后量子 TLS。** 网关和更新器建立的每个 TLS 连接都优先提供 `X25519MLKEM768`，对方不支持时回退到经典算法组。Compose 包中的 Caddy 也接受只提供 P-384 的客户端，AWS 模板的负载均衡器改用后量子策略。`kaeso-instance tls check` 会显示每个地址协商的结果（见[后量子密码学](post-quantum.md#检查安装实例)）。
- **搜索引擎。** 控制台和网关通过 `robots.txt` 和 `X-Robots-Tag` 要求搜索引擎和 AI 爬虫不要访问。要允许它们索引登录页，请设置 `KAESO_SEARCH_ENGINES`（见[搜索引擎](domains-and-tls.md#搜索引擎)）。
- **匿名使用报告。** 网关每天一次告知 `update.kaeso.app` 其版本、更新渠道、运行方式、CPU 架构和副本数量，以及前一天模型请求数量的范围，不带任何标识；从不发送名称、地址或内容。在您同意之前它保持关闭：控制台会询问实例管理员一次，展示确切的报告并提供两个同等的回答，得到同意之前不会发送任何内容。无人登录的实例只有在 `.env` 中设置 `KAESO_USAGE_REPORT=on` 时才会发送；设置为 `off` 则从不发送，也不会询问（[Kaeso 回传的数据](usage-report.md)）。
- **发送反馈。** 所有登录控制台的人都能在账户菜单中找到**发送反馈**。网关用首次反馈时生成的密钥签名后，把他们写的内容转发给 `update.kaeso.app`；关闭使用报告不会关闭它。若要隐藏，请在 `.env` 中添加 `KAESO_FEEDBACK=off`，或在**设置** › **实例** › **更新**中关闭（[来自控制台的反馈](feedback.md)）。
- **发往 Kaeso 服务的请求不含版本号。** 版本检查、[模型数据](../kpmr/sync.md)获取、使用报告和反馈都发送不含网关版本号的 `User-Agent: kaeso-gateway`。版本号只会通过实例管理员同意的使用报告，以及发送者附上技术细节的反馈，到达 `update.kaeso.app`。

应用的变化：

- **永不结束的视频和图片生成。** 启动一天后仍未结束的视频或 ElevenLabs 图片生成会以 `failed` 结束，错误代码为 `expired`，或 ElevenLabs 的 `failure_reason` 为 `timeout`，按服务商最后的说法计费，并释放所占用的预算（见[视频](../api/videos.md#费用和日志)）。旧版本已停止询问的任务会在升级后网关第一次处理其任务时结束，请求日志把每次结束显示为 `videos/expired` 或 `flows/image/expired`。
- **回复中的费用。** 对 Playground 以及所有者拥有 `costs.view` 的密钥，回复的用量对象默认带有 `cost`（见[回复中的费用](../api/replies.md#回复中的费用)）。如果项目的应用会拒绝不认识的字段，请在项目设置中关闭**回复中的费用**。
- **重试。** 再试一次也无法解决的错误带有 `x-should-retry: false`。已用尽的预算会发送 `Retry-After`，值为距重置的秒数；在 OpenAI 格式中，它是 429 `insufficient_quota`，而不是速率限制（见[重试](../api/errors.md#重试)）。
- **防护规则拒绝**在新检查的端点上，按应用的格式返回 400，在 Cohere 重排序格式中返回 498；ElevenLabs 和 Deepgram 应用以前收到 500 的拒绝，现在收到 400。
- **Chat Completions 流中的用量。** 使用 `stream_options.include_usage` 时，用量只出现一次，位于最后一个 `choices: []` 的块中，之前的每个块都带有 `usage: null`，与 OpenAI 的发送方式一致。
- **Token 计数**：对服务商无法计数的模型，返回 Kaeso 的估算值并标记 `kaeso-adapted: count_estimated`，而不再返回 400。
- **别名名称。** 新建或重命名别名时，如果名称与另一个别名仅在大小写、`_` 或 `-` 上不同，会被拒绝。现有的这类别名仍可通过确切名称使用，控制台会将其标记为**名称冲突**（见[应用显示的名称](../console/aliases.md#应用显示的名称)）。
- **仅限控制台的路由。** 专供控制台会话使用的项目路由，例如 Playground 的路由，会以 403 `permission_denied` 拒绝具有平台访问权限的项目密钥、组织平台密钥和智能体。
- **允许的网络约束智能体和门户登录。** 这可能使目前正常工作的智能体无法使用。在设有[允许的网络](../console/api-keys.md#允许的网络)的组织或项目中，连接到 Kaeso MCP 服务器的智能体和登录到 MCP 门户的客户端只能在这些网络之内使用，与 API 密钥相同。网页版 Claude 以及其他从开发商服务器访问 Kaeso 的客户端，在列表不包含这些服务器地址时将无法在那里使用。控制台会话不受影响。
- **MCP 工具名称。** Kaeso 的 MCP 服务器按路由为工具命名，不再重复路径中的 ID：`get_orgs_org_projects_project_logs` 现在是 `get_project_logs`，名称最长 48 个字符，Gemini CLI 不再截短名称。旧名称已弃用：在 0.7.x 中用旧名称调用仍然有效，从下一个次版本起将不再有效。工具列表只显示新名称，因此按名称允许工具的客户端设置（例如 Claude Code 的 `permissions.allow`）现在就需要改用新名称（[工具](../api/mcp.md#工具)）。
- **MCP 工具集。** 连接到 Kaeso MCP 服务器的智能体从核心工具开始：组织和项目、用量、请求日志和正在运行的请求，以及项目的模型、别名和密钥。每次调用模型都发送所有已列出工具的客户端（例如 Codex 和 Gemini CLI）发送的内容因此约为之前的十分之一。智能体通过 `search_tools`、`describe_tools` 和 `call_tool` 使用其他所有工具，并通过 `enable_toolsets` 把工具集加入其列表。如需像以前一样列出全部工具，请在服务器地址后加上 `?toolsets=all`（[工具集](../api/mcp.md#工具集)）。

较新的版本迁移数据库后，0.7.0 的网关无法再记录用量。从 0.7.0 滚动更新期间，例如在 Kubernetes 或某个平台上，它会继续响应请求，但这些请求的消耗不会出现在用量和预算中。请在更新前停止 0.7.0 的网关；0.7.1 及更高版本在被替换之前会正确计数。Compose 会先停止旧网关再启动新网关，因此 Compose 安装不会遇到这种情况。

## 升级到 0.7.0

> [!IMPORTANT]
> **升级前**，请检查三项 0.6.0 接受、而 0.7.0 会在启动时拒绝的设置。请在 `.env`、`compose.override.yaml`、`KAESO_CONFIG` 指向的文件或您所用平台的变量中查看：
>
> - `KAESO_KPMR_INTERVAL`（`kpmr.interval`）低于 `5m`：请设为 `5m` 或更长，或将其删除以使用 `auto`。
> - `KAESO_MCP_SERVERS_SYNC_INTERVAL`（`mcp_servers.sync_interval`）低于 `1m`：请设为 `1m` 或更长，或将其删除。
> - 设置了 `KAESO_SMTP_USER`（`smtp.user`）但没有 `KAESO_SMTP_PASSWORD`（`smtp.password`）：请补上密码；对于无需身份验证的服务器，请删除该用户名。

| 设置 | 0.6.0 | 0.7.0 |
| --- | --- | --- |
| `KAESO_KPMR_INTERVAL`（`kpmr.interval`） | 接受任何大于零的时长，最多每 5 分钟同步一次 | `auto`，或至少 `5m` |
| `KAESO_MCP_SERVERS_SYNC_INTERVAL`（`mcp_servers.sync_interval`） | 把更短的间隔提高到一分钟 | 至少 `1m` |
| `KAESO_SMTP_USER`（`smtp.user`） | 未设置密码时，不经身份验证发送邮件 | 需要 `KAESO_SMTP_PASSWORD`；对于无需身份验证的服务器，请删除该用户名 |

带有其中任何一项设置的网关会在启动时、在访问数据库之前停止，其错误信息会写出该设置、它的值以及修正方法。`kaeso-instance config check` 会输出同样的错误（[网关不断重启](troubleshooting.md#网关不断重启)）。带有这类设置的更新会这样结束：

- **通过更新器更新：** 更新会在切换任何内容之前停止，放回 `compose.yaml`，0.6.0 继续运行。**设置** › **实例** › **更新**将这次更新列为**未安装**，原因是您的 Compose 文件包含更新器无法应用的修改；`GET /platform/v1/instance/updates/jobs` 和 `docker compose logs updater` 会显示写出该设置的拒绝信息。请更正该设置，用 `docker compose up -d --wait` 使其生效，然后再次更新；自动更新会在下一个窗口重试。如果 `KAESO_CONFIG` 指向更新器无法从安装目录读取的文件，例如位于命名卷中的文件，更新也会这样停止：此时请改用安装脚本更新。
- **使用安装脚本：** 它会在停止旧网关之前用新网关检查设置，输出错误，放回 `compose.yaml`，并让 0.6.0 继续运行。如果某次更新在 0.7.0 启动之前就中断了（例如镜像下载失败），再次运行安装脚本时，它会在启动 0.7.0 之前再次检查设置。
- **手动更新或在平台上：** 新网关会在启动时停止。请更正该设置并运行 `docker compose up -d --wait`，或重新部署。

在 0.7.0 中，空的 `KAESO_CONFIG` 与其他变量一样视为未设置，而 0.6.0 会因此停止。

在先启动新网关、再停止旧网关的平台上，例如 Render、Railway 或 DigitalOcean App Platform，新网关迁移数据库后，旧网关无法再把最后的请求计入每日用量汇总。**分析**和支出预算会缺少这些请求；请求日志仍会保留它们。

## 下一步

- [备份和主密钥](backups.md)：每次升级前先备份。
- [实例的工作原理](how-it-works.md#保持不变的名称)：了解每个版本都保留的名称，确保升级后能找到数据。

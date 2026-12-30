---
title: 故障排除
description: 找到在实例上看到的消息或现象，并加以解决。
order: 15
---

找到您看到的消息或现象，然后按对应的方法解决。大多数问题都会出现在网关日志中，日志会指明涉及的设置、请求或服务：

```bash
docker compose logs --tail 100 gateway
```

## 网关不断重启

设置缺失或无效时，网关会停止，其容器随即重启。`docker compose up -d --wait` 因此在网关上失败。

1. 运行 `docker compose logs --tail 20 gateway`，找到以 `configuration:` 开头的那一行。它会指明是哪项设置，但从不显示其值。
2. 在 `compose.override.yaml` 中更正该设置；如果它属于 [.env 中的设置](configuration.md#env-中的设置)，就在 `.env` 中更正。
3. 再次运行 `docker compose up -d --wait`。

`docker compose run --rm --no-deps gateway config check` 会在不启动网关、不连接数据库的情况下检查设置：它输出相同的错误，列出不对应任何设置的 `KAESO_*` 变量，出错时以 1 退出。

## Compose 要求在 .env 中设置变量

`.env` 缺少必需的变量，Compose 拒绝启动并指明该变量，例如 `set KAESO_DOMAIN in .env`。

1. 在 `.env` 中设置 `KAESO_DOMAIN`、`POSTGRES_PASSWORD`、`POSTGRES_SUPERUSER_PASSWORD`、`CLICKHOUSE_PASSWORD` 和 `VALKEY_PASSWORD`。
2. 确认 `master-keys` 位于 `compose.yaml` 旁边。
3. 再次运行 `docker compose up -d --wait`。

## KAESO_SMTP_HOST is required

网关没有可用来发送邮件的 SMTP 服务器。

1. 按[设置 SMTP](email.md#设置-smtp) 中的说明，把 SMTP 服务器写进 `.env`。
2. 或者，要在没有 SMTP 服务器的情况下试用 Kaeso，在 `.env` 中设置 `KAESO_MAIL_TRANSPORT=log`。
3. 运行 `docker compose up -d --wait`。

## Stored secrets are encrypted with master keys that are not configured

数据库中有机密是用 `master-keys` 中缺少的主密钥加密的。消息会指明该密钥 ID。

1. 在您保存的主密钥副本中找到该 ID 对应的密钥。
2. 把它加回 `master-keys`，放在当前使用的密钥之后（[轮换主密钥](backups.md#轮换主密钥)）。
3. 用 `docker compose up -d --wait --force-recreate gateway` 重新创建网关。

## The database was migrated by a newer version of Kaeso

较旧的网关正在已被较新版本迁移过的数据库上启动，而迁移无法撤销。

1. 重新启动较新版本的 `compose.yaml`。
2. 要回到较旧的版本，请恢复升级前的备份（[降级](upgrades.md#降级)）。

## PostgreSQL 拒绝网关的密码

PostgreSQL 的卷创建之后，`.env` 中的 `POSTGRES_PASSWORD` 被修改了。PostgreSQL 仍保留当时的密码。

1. 把原来的密码放回 `.env`。
2. 运行 `docker compose up -d --wait`。

## 网站没有证书

Caddy 无法为 `KAESO_DOMAIN` 获取证书，通常是 DNS 或防火墙的原因。

1. 在实例文件夹中再次运行安装脚本。它会说明原因，并显示证书颁发机构的回应；该回应也在 `docker compose logs caddy` 中。
2. 确认域名的 DNS 记录指向服务器，且端口 80 和 443 已向互联网开放。
3. 运行 `docker compose restart caddy`。

## 没有设置链接，或链接已过期

设置链接仅可使用一次，24 小时内有效，并且只在实例还没有用户时可用。打印一个新链接：

```bash
docker compose exec gateway kaeso-instance setup-link
```

如果 Kaeso 已经设置完成，命令会提示这一点。设置页面也会显示同样的内容，并提供登录链接。请直接在您的域名上登录。

## 收不到邮件

网关无法连接 SMTP 服务器，或服务器拒绝了邮件。

1. 在**设置** › **实例** › **系统**中选择**发送测试邮件**。
2. 在网关日志中查看 SMTP 服务器的回应。没有控制台时，`docker compose exec gateway kaeso-instance mail test you@example.com` 会发送一封测试邮件并输出回应。
3. 检查 `.env` 中的 `KAESO_SMTP_HOST`、`KAESO_SMTP_PORT`、`KAESO_SMTP_TLS` 和凭据，并确认服务器允许以 `KAESO_SMTP_FROM` 发信。

设置 `KAESO_MAIL_TRANSPORT=log` 时，网关只记录邮件，从不发送（[邮件](email.md)）。

## 请求失败

错误以应用所调用的格式返回，消息会说明该怎么做。[错误](../api/errors.md)列出了所有错误，以下是最常见的几种：

| 状态码 | 原因 | 解决方法 |
| --- | --- | --- |
| 400 | 没有为模型的服务商设置服务商密钥 | 在**服务商**中添加一个，或为项目分配一个 |
| 401 | 密钥缺失、未知、已停用、已归档或已过期 | 检查应用发送的密钥，以及它在 **API 密钥**中的状态 |
| 404 | 模型不在项目的目录中，或该密钥或其成员无权使用它 | 在**模型**中添加它，或调用目录中已有的模型；如果它已在目录中，请检查该密钥及其成员的模型访问范围 |
| 429 | 速率限制或预算，或同一地址的未知密钥过多 | 等待 `Retry-After`，或提高消息中指明的限额 |
| 502、504 | 无法连接服务商、服务商未及时响应，或返回的响应大于 `KAESO_BODY_LIMITS_PROVIDER_RESPONSE` | 查看服务商的状态；请求日志会显示其错误 |
| 503 | PostgreSQL 不可用，Valkey 不可用而无法检查硬性预算，或网关正在重启 | 检查 [`/readyz`](monitoring.md#健康检查) 和 `docker compose logs postgres valkey` |

在 OpenAI 格式中，网关自身的部分 503 错误会以 500 返回。

## 流在一分钟后中断

应用和 Kaeso 之间的代理或负载均衡器关闭了空闲太久的连接。

1. 在 `compose.override.yaml` 中把 `KAESO_STREAMS_KEEPALIVE_INTERVAL` 调低到代理的空闲超时以下。默认值是 15 秒。
2. 在您自己的代理后面时，关闭网关所服务的每个路径的响应缓冲（[使用自己的反向代理](domains-and-tls.md#使用自己的反向代理)）。

[长时间的流](domains-and-tls.md#长时间的流)介绍了保活机制。

## 请求日志缺失或延迟

日志条目会在请求后几秒内出现。如果一直没有出现，说明 ClickHouse 不接受写入：`/readyz` 报告 `degraded`，`kaeso_log_buffer_rows` 持续增长。如果控制台完全不显示**请求日志**，且 `/readyz` 把 `clickhouse` 报告为 `off`，说明该实例不保存请求日志（[选择请求日志的保存方式](installation.md#选择请求日志的保存方式)）。

1. 运行 `docker compose logs clickhouse`，解决其中报告的问题。
2. 在网关日志中搜索 `ClickHouse migrations failed`。

日志行会在网关内存中等待，最多到 `KAESO_LOGS_BUFFER_SIZE`，之后 Kaeso 会丢弃最旧的行。

## 其他服务代替 ClickHouse 应答

`kaeso-instance migrate` 或网关日志显示 `something between Kaeso and ClickHouse answered in its place`，并附上状态码、`server` 标头和应答开头的内容。[`/readyz`](monitoring.md#健康检查) 会在 `clickhouse_reason` 中给出状态码。应答来自代理、负载均衡器或服务网格，或者来自 ClickHouse 的 HTTP 接口以外的端口。ClickHouse 没有执行查询，因此原因不在它的用户和权限。

1. 检查 `KAESO_CLICKHOUSE_URL` 是否为 ClickHouse HTTP 接口的地址，端口为 8123，使用 TLS 时为 8443。
2. 如果内容是 `RBAC: access denied`，且服务器为 `envoy` 或 `istio-envoy` 之类，说明服务网格的策略拒绝了该 Pod。请放行网关和迁移 Job 的服务账号（[服务网格](platforms/kubernetes.md#服务网格)）。
3. 如果是 502、503 或 504，说明代理无法访问 ClickHouse。Kaeso 会继续重试；请检查 ClickHouse 是否在运行。

如果是 ClickHouse 自身因缺少权限而拒绝，消息会改为给出缺少的权限和要执行的 `GRANT` 语句（[使用您自己的 ClickHouse](installation.md#使用您自己的-clickhouse)）。

## Kaeso 无法连接数据库

控制台和 Platform API 返回 503，并显示“Kaeso 暂时无法连接数据库，请稍后重试。”PostgreSQL 已停止或拒绝连接，[`/readyz`](monitoring.md#健康检查) 返回 `not_ready`。

1. 运行 `docker compose ps postgres` 和 `docker compose logs postgres`。
2. 解决问题的根源。最常见的是磁盘已满或密码被修改。

数据库一恢复，请求就会重新正常工作，无需重启。在 Kubernetes 上，长时间故障期间启动的网关可能要等待最多五分钟才会再次尝试；运行 `kubectl --namespace kaeso rollout restart deployment/kaeso-gateway` 可省去等待。当请求需要 Valkey 或 ClickHouse 却无法连接时，Platform API 也会返回同样的 503。

如果网关日志显示服务器 `takes no writes`，说明 `KAESO_POSTGRES_URL` 连到了备库，故障切换后的一段时间内会出现这种情况。一旦该地址指向主库，请求就会恢复正常（见[多个网关](scaling.md#postgresql-故障切换时)）。

## 磁盘已满

控制台显示“Kaeso 数据库的磁盘已满”，或者**设置** › **实例** › **系统**在[**需要检查的事项**](../console/instance-administration.md#检查系统)中指出磁盘已满。网关日志中有存储自身的报错：PostgreSQL 为 `No space left on device`，ClickHouse 为 `NOT_ENOUGH_SPACE`。

- **PostgreSQL：** 模型请求照常进行，但需要更多空间的内容无法保存。如果预写日志没有空间，PostgreSQL 会停止运行，这时 [Kaeso 无法连接数据库](#kaeso-无法连接数据库)。
- **ClickHouse：** 请求照常进行，其日志在网关内存中等待。如果网关在此期间停止，这些日志就会丢失。

1. 用 `df -h` 和 `docker system df` 找出占用空间的内容。
2. 腾出空间：`docker image prune -a` 会删除没有容器使用的镜像，例如旧版本的镜像。也可以扩大磁盘。切勿手动删除 PostgreSQL 或 ClickHouse 卷中的文件。
3. 如果 PostgreSQL 已停止，请运行 `docker compose up -d --wait`。

有了空间后，Kaeso 会自行恢复。为避免请求日志再次写满磁盘，请缩短其保留时间（[保留期](../console/log-retention.md#保留期)）。

## 服务器时钟不准确

身份验证器应用的每个验证码都被拒绝、单点登录失败，或者请求日志中的时间不正确。Kaeso 会将自己的时钟与提供模型数据和版本信息的服务器进行比较。偏差超过一分钟时，**设置** › **实例** › **系统**会在[**需要检查的事项**](../console/instance-administration.md#检查系统)中显示偏差多少，网关日志中也会出现 `a setting to check`，并附上 `clock` 和偏差秒数。

1. 在服务器上运行 `timedatectl`，查看是否有 `System clock synchronized: yes`。
2. 如果显示 `no`，请运行 `sudo timedatectl set-ntp true`。如果时钟仍不准确，请放行 UDP 123 端口的出站流量，或指定您网络中的时间服务器。

时钟偏差超过一天期间，Kaeso 会推迟那些按日期执行且无法撤销的操作：不会删除宽限期已过的组织，也不会把项目从看似已停用的模型上迁走。日志中会说明这一点。请求日志除外：ClickHouse 按其所在服务器的时钟删除日志，如果该时钟超前的时间超过日志的保留期，日志就会被过早删除。

容器使用服务器的时钟，因此无需重启。既无法访问 KPMR 也无法获取版本信息的实例，无法发现时钟不准确。

## 更新器不见了

**设置** › **实例** › **更新**显示更新器已关闭或没有响应，新版本也不再自动安装。通常是 `.env` 少了一行，例如重新编写了该文件，或从旧副本恢复了它。没有 `COMPOSE_PROFILES=updater` 时，Docker Compose 会略过更新器，而且不给出任何提示。

1. 在安装目录中运行 `docker compose config --services`。如果列表中有 `updater`、`updater-init`、`docker-proxy` 和 `docker-filter`，说明更新器属于该实例。
2. 如果没有，请重新开启更新器。安装程序会补上 `.env` 中缺少的内容：

```bash
curl -fsSL https://kaeso.app/install.sh | sh -s -- --updater
```

3. 如果有，请运行 `docker compose ps -a updater docker-proxy docker-filter`，并查看未运行的那个服务的日志。如果更新器因缺少 `KAESO_UPDATER_TOKEN` 或 `KAESO_DIR` 而停止，日志会指出该设置。

也可以手动补上这些行，见[开启更新器](upgrades.md#开启更新器)。

## 有人丢失了双重验证

实例管理员可以在**设置** › **实例** › **用户**中，在该用户的侧滑面板里选择**重置双重验证**。如果没有能登录的实例管理员，就在服务器上重置：

```bash
docker compose exec gateway kaeso-instance user reset-2fa owner@example.com
```

无论哪种方式，Kaeso 都会移除该用户的身份验证器应用和恢复码，结束其会话，并向其发送一封邮件。在要求双重验证的地方，用户下次登录时需要重新设置。

## 两个账户共用一个地址

Kaeso 将仅在写法上不同的邮箱地址视为同一个地址，包括大小写、带重音的字母写成一个字符或字母加重音符号，以及全角字母。在 Kaeso 采用这种比较方式之前创建的账户可能共用一个地址。

此时 Kaeso 不会通过该地址让其中任何一个账户登录，也不会向任何一个发送链接，并记录 `accounts share one canonical email address; refusing to look either up by it` 及两个用户 ID。实例管理员在**设置** › **实例** › **用户**中找到这两个账户，删除不应存在的那个。之后另一个账户即可像以前一样登录。

## 无人能通过单点登录登录

在没有密码的实例上，身份提供商出故障后就没有任何登录途径。不要重新开启密码登录：请用 `kaeso-instance user list --instance-admins` 找到实例管理员的地址，再为其打印一次性登录链接，见[重新登录](sign-in.md#重新登录)。

## 有人报告了请求 ID

网关以调用方无法解决的方式失败了，原因记录在它的日志中。控制台显示“网关出现问题；请将请求 req_… 报告给管理员。”

1. 在日志中搜索该 ID：`docker compose logs gateway | grep req_…`。
2. 阅读带有原因的 `internal error` 那一行。

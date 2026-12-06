---
title: 配置
description: Kaeso 实例的每项设置、它们的位置，以及网关如何读取它们。
order: 6
---

实例的设置保存在 `compose.yaml` 旁边。[第一张表](#env-中的设置)中的变量写在 `.env` 里，网关的其他设置都写在 `compose.override.yaml` 里：

```yaml title="compose.override.yaml"
services:
  gateway:
    environment:
      KAESO_STREAMS_KEEPALIVE_INTERVAL: 10s
```

用 `docker compose up -d --wait` 应用修改。只写在 `.env` 里的网关设置永远到不了网关，因为 Compose 只传递第一张表中的变量。

## .env 中的设置

`compose.yaml` 从 `.env` 读取这些变量，并由此得出网关的数据库 URL、主密钥文件和公开 URL。

| 变量 | 必填 | 设置内容 |
| --- | --- | --- |
| `KAESO_DOMAIN` | 是 | Caddy 提供服务并为其申请证书的域名。公开 URL 为 `https://` 加该域名。 |
| `POSTGRES_PASSWORD` | 是 | PostgreSQL 用户 `kaeso` 的密码，网关以该用户登录。 |
| `POSTGRES_SUPERUSER_PASSWORD` | 是 | PostgreSQL 超级用户 `postgres` 的密码。Kaeso 从不使用它。 |
| `CLICKHOUSE_PASSWORD` | 是 | ClickHouse 用户 `kaeso` 的密码。即使自带的 ClickHouse 已关闭，Compose 仍会检查它。 |
| `KAESO_CLICKHOUSE_URL` | 否 | 您自己的 ClickHouse 的 URL，或留空以关闭请求日志（[选择请求日志的保存方式](installation.md#选择请求日志的保存方式)）。 |
| `VALKEY_PASSWORD` | 是 | Valkey 要求每个连接提供的密码。 |
| `KAESO_PUBLIC_URL` | 否 | 公开 URL 不是 `https://` 加域名时使用，例如在您自己的代理后面。 |
| `KAESO_SMTP_HOST`、`KAESO_SMTP_PORT`、`KAESO_SMTP_TLS`、`KAESO_SMTP_USER`、`KAESO_SMTP_PASSWORD`、`KAESO_SMTP_FROM` | 除非只记录邮件，否则需要 `KAESO_SMTP_HOST` | 网关发送邮件的方式（[电子邮件](#电子邮件)）。 |
| `KAESO_MAIL_TRANSPORT` | 否 | 设为 `log` 时只记录邮件，不发送。 |
| `KAESO_UPDATER_TOKEN`、`COMPOSE_PROFILES` | 否 | 网关和更新器共享的令牌，以及用于启动更新器的 `updater`（[更新器](upgrades.md#更新器)）。 |
| `KAESO_DIR` | 使用更新器时 | 实例文件夹，也是更新器的 Docker 代理唯一允许绑定挂载的来源。 |
| `DOCKER_SOCKET` | 否 | Docker 套接字不在 `/var/run/docker.sock` 时，供更新器使用的路径。 |
| `KAESO_SEARCH_ENGINES` | 否 | 设为 `true` 时，搜索引擎和 AI 爬虫可以将登录页面编入索引；默认的 `false` 让整个实例不被它们收录。Compose 会把它传给网关和控制台（[搜索引擎](#搜索引擎)）。 |
| `KAESO_TRUSTED_PROXIES` | 否 | 网关信任其 `X-Forwarded-For` 的代理网段，默认为 `127.0.0.0/8,::1/128` 和 `EDGE_SUBNET`。请设为您自己代理的地址（[使用自己的反向代理](domains-and-tls.md#使用自己的反向代理)）。 |
| `EDGE_SUBNET` | 否 | `edge` 网络的子网，默认为 `172.30.83.0/24`，网关信任来自该子网的 `X-Forwarded-For`。服务器已在使用这个网段时请修改它。 |
| `GATEWAY_REPLICAS` | 否 | 运行多少个网关，默认 `1`；Caddy 把请求分发到它们（[多个网关](scaling.md)）。 |
| `CADDY_MEMORY`、`GATEWAY_MEMORY` 等，`CADDY_PIDS`、`GATEWAY_PIDS` 等，以及 `VALKEY_MAXMEMORY` | 否 | 各服务的内存和进程数上限，以及 Valkey 存放数据的内存（[容器限制](#容器限制)）。 |

密码中只用字母和数字，就像 `openssl rand -hex` 生成的那样，因为它们会写进连接 URL。PostgreSQL 保留卷创建时的密码，之后修改 `POSTGRES_PASSWORD` 会让网关无法登录。ClickHouse 和 Valkey 每次启动时都从 `.env` 读取密码。

## 容器限制

`compose.yaml` 中的每个服务都有内存上限和进程数上限。默认值适合[最低配置的服务器](requirements.md#服务器)；某个服务需要更多资源时，在 `.env` 中调高对应的值：

| 服务 | 内存 | 进程数 |
| --- | --- | --- |
| `caddy` | `CADDY_MEMORY`，`512m` | `CADDY_PIDS`，`256` |
| `gateway` | `GATEWAY_MEMORY`，`2g` | `GATEWAY_PIDS`，`1024` |
| `console` | `CONSOLE_MEMORY`，`256m` | `CONSOLE_PIDS`，`128` |
| `postgres` | `POSTGRES_MEMORY`，`2g` | `POSTGRES_PIDS`，`512` |
| `clickhouse` | `CLICKHOUSE_MEMORY`，`4g` | `CLICKHOUSE_PIDS`，`4096` |
| `valkey` | `VALKEY_MEMORY`，`1g` | `VALKEY_PIDS`，`128` |
| `updater` | `UPDATER_MEMORY`，`256m` | `UPDATER_PIDS`，`128` |
| `docker-proxy` | `DOCKER_PROXY_MEMORY`，`128m` | `DOCKER_PROXY_PIDS`，`64` |

内存使用 Docker 的单位，例如 `768m` 或 `3g`。Docker 会停止并重新启动达到内存上限的服务。ClickHouse 会按上限自行调整内存用量。PostgreSQL 把上限的四分之一用作共享缓冲区，并按四分之三的缓存规划查询。

Valkey 把数据保持在 `VALKEY_MAXMEMORY` 之内，默认 `512mb`，低于 `VALKEY_MEMORY`，因此 Valkey 不会因内存不足被停止。它从不为腾出空间而驱逐键，因此速率或预算计数器不会在无提示的情况下丢失。

Valkey 满时会拒绝新键。在重新有空间之前，网关改为从 PostgreSQL 而不是缓存读取。它会放行受速率限制和软预算约束的请求，并对受硬预算约束的请求返回 `503`。Valkey 的大部分内存用于[推理连续性](#推理连续性)，其上限由 `continuity.reasoning_ttl` 决定。

Docker 会在每个服务的日志达到 10 MB 时轮转，并保留五个文件。

## 网关读取设置的方式

- **环境变量。** 每项设置都有一个，例如 `KAESO_LOG_LEVEL`。空变量视为未设置。
- **TOML 文件。** `KAESO_CONFIG=/etc/kaeso/kaeso.toml` 从文件读取设置，使用下表中的 TOML 键；`KAESO_CONFIG` 为空时不读取文件。环境变量优先于文件，不是设置的键会报错。[`kaeso.example.toml`](https://github.com/logicplanes/kaeso/releases/latest/download/kaeso.example.toml) 设置了除机密以外的每项设置。
- **从文件读取机密。** 每个机密都可以改从 `<VARIABLE>_FILE` 指定的文件读取，例如 `KAESO_MASTER_KEYS_FILE=/run/secrets/master_keys`。末尾的换行符会被忽略，两者同时设置会报错。
- **启动时检查。** 设置缺失或无效时，网关不会启动。错误消息会指明该设置，但从不打印机密。`kaeso-gateway config check` 在不启动网关的情况下执行同样的检查（[网关不断重启](troubleshooting.md#网关不断重启)）。不对应任何设置的 `KAESO_` 变量会被忽略，并在日志中留下警告。

| 类型 | 取值 |
| --- | --- |
| 文本 | 文本、URL、地址（`0.0.0.0:8080`）、由整数和单位组成的时长（`250ms`、`10s`、`5m`、`24h`、`2d`，或组合成 `1h 30m`）、大小（`32MiB`、`1MB` 或字节数）以及列出的选项 |
| 布尔 | `true` 或 `false`；也接受 `1` 和 `0`、`yes` 和 `no`、`on` 和 `off` |
| 整数 | 零或正整数 |

## 设置

### 监听

| 变量<br>TOML 键 | 类型 | 默认值 | 作用 |
| --- | --- | --- | --- |
| `KAESO_LISTEN`<br>`listen` | 文本 | `0.0.0.0:8080` | 模型 API、Platform API 和健康检查的地址。 |
| `KAESO_METRICS_LISTEN`<br>`metrics_listen` | 文本 | `127.0.0.1:9100` | Prometheus 指标的地址。切勿公开转发。网关镜像设置为 `0.0.0.0:9100`，使从容器发布的端口能够访问它；[健康状态和指标](monitoring.md#指标)说明了做法。 |
| `KAESO_PUBLIC_URL`<br>`public_url` | 文本 | 必填 | 用户和应用使用的地址，例如 `https://kaeso.example.com`，不带路径。必须是 `https`，开发时可在回环地址上使用 `http`。 |
| `KAESO_TRUSTED_PROXIES`<br>`trusted_proxies` | 文本 | `127.0.0.0/8,::1/128` | 以逗号分隔的代理网段，网关信任来自这些代理的 `X-Forwarded-For`。TOML 文件中的 `trusted_proxies = ""` 不信任任何代理；空变量保留默认值。 |
| `KAESO_SHUTDOWN_GRACE`<br>`shutdown_grace` | 文本 | `30s` | 收到关闭信号后，进行中的请求和流还能运行多久。届时仍未结束的以 503 结束，并照常计费和记录。Compose 给网关 75 秒时间停止；调高此值时，请在 `compose.override.yaml` 中把 `gateway` 服务的 `stop_grace_period` 调高同样的幅度。 |
| `KAESO_SERVER_HEADER_READ_TIMEOUT`<br>`server.header_read_timeout` | 文本 | `30s` | 客户端发送请求头、或在两次请求之间保持连接空闲的最长时间；1s 到 10m。它从不中断正在进行的回复。 |
| `KAESO_SERVER_BODY_READ_TIMEOUT`<br>`server.body_read_timeout` | 文本 | `30s` | 网关等待请求体下一部分的最长时间，超时后以 400 拒绝请求；1s 到 10m。 |
| `KAESO_SERVER_BODY_READ_DEADLINE`<br>`server.body_read_deadline` | 文本 | `60s` | 网关等待整个请求体的最长时间，无论各部分到达得多均匀，超时后以 400 拒绝请求；1s 到 1h。32 MiB 的请求体（模型 API 的默认上限）以 4.5 Mbit/s 传输即可按时到达；应用的网络更慢时请调高此值。 |
| `KAESO_SERVER_MAX_CONNECTIONS`<br>`server.max_connections` | 整数 | `4096` | 网关同时服务的连接数，来自应用或前置代理。更多连接会在操作系统的队列中等待，直到有连接关闭。默认值与 Linux 默认的监听队列 `net.core.somaxconn` 相同。每个打开的流还会占用一个到服务商的连接，因此网关在启动时会尽量提高其打开文件数上限，若仍低于此数值的两倍加 256，则发出警告。将 `kaeso_connections_open` 与 `kaeso_connections_max` 对比，可以看出网关离此上限有多近（[指标](monitoring.md#指标)）。 |

在 `http` 回环地址上（例如 `http://localhost:8080`），会话 Cookie 不带 `Secure` 和 `__Host-` 前缀，因此控制台可以在您的电脑上通过普通 HTTP 使用。

### 浏览器应用

| 变量<br>TOML 键 | 类型 | 默认值 | 作用 |
| --- | --- | --- | --- |
| `KAESO_CORS_ALLOWED_ORIGINS`<br>`cors.allowed_origins` | 文本 | — | 以逗号分隔的 Web 应用的源，这些应用可以从浏览器调用模型 API，例如 `https://app.example.com,http://localhost:5173`。只有它们获得 CORS 响应头，且仅限 `/v1`、`/v1beta` 和 `/v2`；设为 `*` 时网关不会启动。 |
| `KAESO_CORS_ALLOWED_HEADERS`<br>`cors.allowed_headers` | 文本 | 未设置 | 以逗号分隔的请求头名称，这些源上的浏览器应用除 SDK 的请求头外还可发送，例如供按其路由的[别名路由](../concepts/alias-routes.md)使用的 `x-plan`。名称会转为小写；`*`、不是请求头名称的值、`cookie`、`forwarded` 和 `x-forwarded-…` 会使网关在启动时停止。 |

没有这项设置时，Kaeso 不发送任何 CORS 响应头。[模型 API](../api/model-api.md) 介绍了浏览器应用如何调用 Kaeso。

### 数据库

| 变量<br>TOML 键 | 类型 | 默认值 | 作用 |
| --- | --- | --- | --- |
| `KAESO_POSTGRES_URL`<br>`postgres.url` | 文本，机密 | 必填 | PostgreSQL 连接 URL。 |
| `KAESO_POSTGRES_POOL_SIZE`<br>`postgres.pool_size` | 整数 | `20` | 每个网关实例的 PostgreSQL 连接池大小，至少为 1。后台任务运行时会在连接池之外另开最多 11 条连接，实例管理员每发起一次版本检查再多开一条。PostgreSQL 的 `max_connections` 须为每个实例同时容纳这两部分。 |
| `KAESO_POSTGRES_TCP_KEEPALIVE`<br>`postgres.tcp_keepalive` | 文本 | `0` | PostgreSQL 连接静默多久后网关开始发送 TCP 保活探测，之后按同样的间隔发送；1s 到 1h，`0` 表示不发送。对会故障切换的 PostgreSQL，建议设为 `10s`（见[多个网关](scaling.md#postgresql-故障切换时)）。 |
| `KAESO_POSTGRES_TCP_USER_TIMEOUT`<br>`postgres.tcp_user_timeout` | 文本 | `0` | 网关发往 PostgreSQL 的数据或保活探测最多可以多久得不到应答，超时后网关关闭该连接；1s 到 1h，`0` 表示使用系统的上限（约 15 分钟）。在仍有应答的服务器上运行的长语句永远不会被中断；对会故障切换的 PostgreSQL，建议设为 `30s`。 |
| `KAESO_CLICKHOUSE_URL`<br>`clickhouse.url` | 文本，机密 | — | 带用户和密码的 ClickHouse HTTP URL，例如 `http://kaeso:secret@clickhouse:8123`。不设置或为空时关闭请求日志。 |
| `KAESO_CLICKHOUSE_DATABASE`<br>`clickhouse.database` | 文本 | `kaeso` | 存放请求日志的 ClickHouse 数据库，由字母、数字和 `_` 组成。不存在时网关会创建它。 |
| `KAESO_CLICKHOUSE_READ_TIMEOUT`<br>`clickhouse.read_timeout` | 文本 | `120s` | 读取请求日志或其分析数据时等待 ClickHouse 的最长时间，超时即失败；1s 到 1h。这样，停止应答的 ClickHouse 不会让控制台的请求一直挂起。如果大型安装上较长的分析时间范围需要更多时间，请调大此值。 |
| `KAESO_VALKEY_URL`<br>`valkey.url` | 文本，机密 | 必填 | 带密码的 Valkey（或 Redis）URL，例如 `redis://:secret@valkey:6379`。 |
| `KAESO_VALKEY_KEY_PREFIX`<br>`valkey.key_prefix` | 文本 | `kaeso:` | 每个 Valkey 键和频道的前缀，便于相互信任的多个安装共用一个 Valkey。 |
| `KAESO_VALKEY_CA`<br>`valkey.ca` | 文本 | 未设置 | 签发 Valkey 服务器证书的机构的 PEM，用于机构为私有的 `rediss://` URL，托管数据库通常如此。 |

网关每次使用连接池中的 PostgreSQL 连接之前都会检查它，最多 2 秒。没有应答的连接（例如故障切换后旧服务器的连接悬而未断）会连同在它之前打开的所有连接一起关闭，请求改用新连接：只需等待这 2 秒一次，而不会失败。连接在 30 分钟后更换，以便网关连到服务器的新地址；空闲 5 分钟后也会更换。如果请求在读取当前登录者或其在组织中的权限时连接中断，网关会在另一个连接上再读一次；写入从不发送两次，因为 PostgreSQL 可能在应答丢失之前已经执行了它。

故障切换之后，旧主库可能以备库身份重新上线：它会应答，但不接受写入。网关不会保留通往 `transaction_read_only` 为 `on` 的服务器的新连接：请求最多等待 5 秒，等待一个接受写入的服务器，然后得到 503。PostgreSQL 以只读为由拒绝的第一次写入同样得到 503。一旦有写入被拒绝，或有新连接发现服务器为只读，网关就会更换此前打开的所有连接，因此地址一旦指向新主库，后续写入就会到达新主库。

如果语句运行期间服务器的主机或网络消失，就不会再有任何返回，连错误也没有；默认情况下，该语句会一直等下去。设置 `KAESO_POSTGRES_TCP_KEEPALIVE` 和 `KAESO_POSTGRES_TCP_USER_TIMEOUT`（例如 `10s` 和 `30s`）后，TCP 会在用户超时后结束这样的连接，请求得到 503。PostgreSQL 会故障切换到另一台主机时，请开启这两项。它们默认关闭，因为会让每条语句都付出代价：开启后，网关自行打开每个 PostgreSQL 连接，再通过内存中的套接字交给其数据库库。在 PostgreSQL 与网关位于同一主机的测量中，每次往返约多 75 到 160 微秒，高负载下每秒语句数减半。模型请求很少用到 PostgreSQL，因此主要由控制台和后台任务承担这部分开销。在 PgBouncer 或其他代理之后，超时只能看到代理，因此只有代理本身消失时才会结束连接。两者在 Kaeso 镜像所运行的 Linux 上生效；为 macOS 或 Windows 构建的网关会忽略它们。

### 主密钥

| 变量<br>TOML 键 | 类型 | 默认值 | 作用 |
| --- | --- | --- | --- |
| `KAESO_MASTER_KEYS`<br>`master_keys` | 文本，机密 | 必填 | 格式为 `id:base64,…` 的主密钥，当前使用的排在最前。用 `kaeso-gateway master-key generate` 生成（[备份和主密钥](backups.md)）。 |
| `KAESO_SETUP_EMAIL`<br>`setup.email` | 文本 | 未设置 | 在还没有用户时，网关每次启动都会把一次性设置链接发到此地址，供无法在 shell 中运行 `kaeso-gateway setup-link` 的安装使用。每个发出的链接在完成设置或 `kaeso-gateway setup-link` 打印新链接之前都有效，多个网关同时启动时也是如此；需要 `mail.transport` 为 `smtp`（[首次启动](how-it-works.md#首次启动)）。 |

### 电子邮件

| 变量<br>TOML 键 | 类型 | 默认值 | 作用 |
| --- | --- | --- | --- |
| `KAESO_SMTP_HOST`<br>`smtp.host` | 文本 | — | SMTP 服务器。除非 `mail.transport` 为 `log`，否则必填。 |
| `KAESO_SMTP_PORT`<br>`smtp.port` | 整数 | `587` | SMTP 端口。 |
| `KAESO_SMTP_TLS`<br>`smtp.tls` | 文本 | `starttls` | `starttls`，隐式 TLS 用 `tls`（通常是端口 465），`none` 仅用于本地邮件捕获工具。 |
| `KAESO_SMTP_USER`<br>`smtp.user` | 文本 | — | SMTP 用户名，服务器需要时填写。用户名和密码必须同时设置：只设置其中一个，网关会在启动时停止。 |
| `KAESO_SMTP_PASSWORD`<br>`smtp.password` | 文本，机密 | — | SMTP 密码。 |
| `KAESO_SMTP_FROM`<br>`smtp.from` | 文本 | `Kaeso <kaeso@localhost>` | 每封邮件的发件人。`compose.yaml` 设为 `Kaeso <kaeso@` 加您的域名。 |
| `KAESO_MAIL_TRANSPORT`<br>`mail.transport` | 文本 | `smtp` | `smtp`，或 `log`：只记录每封邮件的类型，从不记录收件人或内容。 |

### 登录

这些设置为整个实例开启或关闭密码和登录链接。控制台会显示它们，在这里关闭的方式无法在控制台中开启。单点登录没有实例设置：组织管理员连接身份提供商后，它就对该组织生效（[登录和单点登录](sign-in.md)）。

| 变量<br>TOML 键 | 类型 | 默认值 | 作用 |
| --- | --- | --- | --- |
| `KAESO_AUTH_PASSWORD`<br>`auth.password` | 布尔 | `true` | 允许用邮箱和密码登录。 |
| `KAESO_AUTH_MAGIC_LINK`<br>`auth.magic_link` | 布尔 | `true` | 允许用邮件中的链接登录。 |
| `KAESO_AUTH_DEMO_USER`<br>`auth.demo_user` | 文本 | — | 将实例变为公开的只读演示：填写一个现有用户的邮箱，每位访客都以该用户身份登录。每位访客只能看到自己的会话，任何内容都无法更改，模型 API 和 MCP 关闭（[运行公开演示](installation.md#运行公开演示)）。 |
| `KAESO_AUTH_OIDC_ALLOW_PRIVATE_NETWORKS`<br>`auth.oidc_allow_private_networks` | 布尔 | `false` | 允许向私有地址和回环地址发出 OIDC 请求和读取 SAML 元数据，用于部署在您自己网络中的身份提供商。仅在允许组织管理员借网关访问您内部网络的情况下开启。链路本地地址和云元数据地址（例如 `169.254.169.254`）始终被拒绝。 |

### 法律页面

如果您的实例对外公开，且运营地的法律要求提供法律声明或隐私政策，请设置这些项。控制台会在登录页面和侧边栏底部菜单中链接已设置的每个页面，并在新标签页中打开。未设置时不显示任何链接。

| 变量<br>TOML 键 | 类型 | 默认值 | 作用 |
| --- | --- | --- | --- |
| `KAESO_LEGAL_IMPRINT_URL`<br>`legal.imprint_url` | 文本 | — | 您的法律声明的 `https` 地址，例如 `https://example.com/imprint`。 |
| `KAESO_LEGAL_PRIVACY_URL`<br>`legal.privacy_url` | 文本 | — | 您的隐私政策的 `https` 地址，例如 `https://example.com/privacy`。 |

### 搜索引擎

控制台的服务器也会从自己的环境中读取此设置，因此请为网关和控制台同样设置 `KAESO_SEARCH_ENGINES`，切勿只设置 TOML 键，因为它只到达网关。`compose.yaml` 会把 `.env` 中的变量传给两者，Helm chart 使用 `searchEngines`，每个平台模板都只在一处设置它（[托管平台](platforms/index.md#每条路径都保持的内容)）。[搜索引擎](domains-and-tls.md#搜索引擎)说明了两种情况下爬虫得到的内容。

| 变量<br>TOML 键 | 类型 | 默认值 | 作用 |
| --- | --- | --- | --- |
| `KAESO_SEARCH_ENGINES`<br>`search_engines` | 布尔值 | `false` | 允许搜索引擎和 AI 爬虫将控制台的登录页面编入索引，其他内容一概不允许。关闭时，`robots.txt` 和每个响应上的 `X-Robots-Tag` 会要求它们不要收录整个实例。如果值不是布尔值，网关和控制台在启动时就会停止。 |

### API 密钥查找失败

| 变量<br>TOML 键 | 类型 | 默认值 | 作用 |
| --- | --- | --- | --- |
| `KAESO_KEY_FAILURES_PER_ADDRESS`<br>`key_failures.per_address` | 整数 | `100` | 每个客户端地址在每个时间窗口内允许的 API 密钥和智能体访问令牌查找失败次数，两个 API 与 MCP 服务器合计。`0` 关闭限流（[API 密钥限流](#api-密钥限流)）。 |
| `KAESO_KEY_FAILURES_WINDOW`<br>`key_failures.window` | 文本 | `1m` | `key_failures.per_address` 的时间窗口，1s 到 1h。被封锁的地址最多等待这么久。 |

### KPMR

网关通过 [KPMR](../kpmr/index.md)（Kaeso Provider & Model Registry）保持模型数据最新。

| 变量<br>TOML 键 | 类型 | 默认值 | 作用 |
| --- | --- | --- | --- |
| `KAESO_KPMR_SYNC`<br>`kpmr.sync` | 布尔 | `true` | 从 KPMR（Kaeso Provider & Model Registry）获取模型数据。没有互联网的实例请关闭，此时使用内置快照。 |
| `KAESO_KPMR_URL`<br>`kpmr.url` | 文本 | `https://kpmr.kaeso.app/v1/catalogue` | 从哪里获取 KPMR 目录：KPMR 或其镜像。必须使用 `https`，localhost 上可用 `http`；重定向必须留在同一主机并使用 `https`，最多 3 次。 |
| `KAESO_KPMR_INTERVAL`<br>`kpmr.interval` | 文本 | `auto` | 多久向 KPMR 询问一次变更：`auto` 跟随目录的 `refresh_seconds`，限定在 5 分钟到 24 小时之间；也可设为至少 5 分钟的时长，例如 `6h`。更短的时长会让网关在启动时停止。 |
| `KAESO_KPMR_PUBLIC_KEYS`<br>`kpmr.public_keys` | 文本 | — | 除 KPMR 内置密钥外还要信任的密钥，以逗号分隔，每个为 `<key id>:<base64 Ed25519 public key>` 或 `<key id>:ml-dsa-87:<base64 ML-DSA-87 public key>`；目录必须对其密钥 ID 下列出的每种算法都带有有效签名，因此以 `kpmr-2026-10:ml-dsa-87:…` 加入 KPMR 的 ML-DSA-87 密钥后，该签名即成为必需。 |

### 汇率

网关获取欧洲央行的参考汇率，用于美元以外的[货币](../concepts/currencies.md)。实例管理员可在控制台中关闭获取。

| 变量<br>TOML 键 | 类型 | 默认值 | 作用 |
| --- | --- | --- | --- |
| `KAESO_EXCHANGE_RATES_URL`<br>`exchange_rates.url` | 文本 | `https://www.ecb.europa.eu/stats/eurofxref/` | 获取欧洲央行欧元参考汇率的文件夹，即欧洲央行自己的或存有 `eurofxref-daily.xml` 和 `eurofxref-hist-90d.xml` 的镜像：`https`，或 localhost 上的 `http`，以 `/` 结尾。 |

### 更新

`updates.channel` 只用于初始化新实例。之后由实例管理员在**实例** › **更新**中修改，更新窗口也在那里设置（[升级](upgrades.md)）。`updates.check` 在每次检查时读取。有更新器且开启 `updates.check` 时，新版本总是在更新窗口内自行安装；关闭它时，网关不会访问任何发布服务器，也不会自行安装任何版本。网关会跳过早期版本读取的 `updates.mode` 和 `KAESO_UPDATES_MODE`，并在日志中警告您删除它们。

| 变量<br>TOML 键 | 类型 | 默认值 | 作用 |
| --- | --- | --- | --- |
| `KAESO_UPDATES_CHECK`<br>`updates.check` | 布尔 | `true` | 每 5 分钟检查一次 Kaeso 新版本。 |
| `KAESO_UPDATES_CHANNEL`<br>`updates.channel` | 文本 | `stable` | 提供哪些版本：`stable`，或 `prerelease` 同时提供预发布版本。 |
| `KAESO_UPDATES_RELEASES_URL`<br>`updates.releases_url` | 文本 | `https://update.kaeso.app/v1/releases.json` | 版本列表的来源：update.kaeso.app，或以 GitHub Releases API 格式响应的镜像。 |
| `KAESO_UPDATES_INSTALLED_WITH`<br>`updates.installed_with` | 文本 | `compose` | Kaeso 的安装方式：`compose`（使用安装脚本或 Docker Compose），或由 [Helm chart](platforms/kubernetes.md) 设置的 `helm`。控制台的**更新**页面会显示对应的更新命令。 |
| `KAESO_USAGE_REPORT`<br>`usage_report` | 布尔 | — | 匿名[使用报告](usage-report.md)，每天在版本检查之后发送一次。未设置时，在实例管理员于控制台中同意之前不会发送任何内容；`on` 不经询问即发送，适用于无人登录的实例；`off` 从不发送，也不会询问。`updates.check` 关闭时也不发送。 |
| `KAESO_FEEDBACK`<br>`feedback` | 布尔 | `true` | 在控制台的账户菜单中提供**发送反馈**；网关把每条消息签名后转发给版本服务器（[来自控制台的反馈](feedback.md)）。关闭后隐藏；`updates.check` 关闭时也会隐藏。实例管理员也可以在控制台中关闭。 |
| `KAESO_UPDATER_URL`<br>`updater.url` | 文本 | `http://updater:8081` | 更新器的地址。 |
| `KAESO_UPDATER_TOKEN`<br>`updater.token` | 文本，机密 | — | 网关和更新器共享的令牌，至少 32 个字符。没有它，网关从不调用更新器。 |

### 服务商调用

| 变量<br>TOML 键 | 类型 | 默认值 | 作用 |
| --- | --- | --- | --- |
| `KAESO_PROVIDERS_OPENAI_BASE_URL`<br>`providers.openai.base_url` | 文本 | `https://api.openai.com` | OpenAI API 的基础 URL。 |
| `KAESO_PROVIDERS_ANTHROPIC_BASE_URL`<br>`providers.anthropic.base_url` | 文本 | `https://api.anthropic.com` | Anthropic API 的基础 URL。 |
| `KAESO_PROVIDERS_DEEPSEEK_BASE_URL`<br>`providers.deepseek.base_url` | 文本 | `https://api.deepseek.com` | DeepSeek API 的基础 URL。 |
| `KAESO_PROVIDERS_XAI_BASE_URL`<br>`providers.xai.base_url` | 文本 | `https://api.x.ai` | SpaceX API 的基础 URL。 |
| `KAESO_PROVIDERS_TOGETHERAI_BASE_URL`<br>`providers.togetherai.base_url` | 文本 | `https://api.together.ai` | Together AI API 的基础 URL。 |
| `KAESO_PROVIDERS_GROQ_BASE_URL`<br>`providers.groq.base_url` | 文本 | `https://api.groq.com/openai` | Groq API 的基础 URL。 |
| `KAESO_PROVIDERS_OPENROUTER_BASE_URL`<br>`providers.openrouter.base_url` | 文本 | `https://openrouter.ai/api` | OpenRouter API 的基础 URL。 |
| `KAESO_PROVIDERS_MISTRAL_BASE_URL`<br>`providers.mistral.base_url` | 文本 | `https://api.mistral.ai` | Mistral API 的基础 URL。 |
| `KAESO_PROVIDERS_VERCEL_BASE_URL`<br>`providers.vercel.base_url` | 文本 | `https://ai-gateway.vercel.sh` | Vercel API 的基础 URL。 |
| `KAESO_PROVIDERS_COHERE_BASE_URL`<br>`providers.cohere.base_url` | 文本 | `https://api.cohere.ai/compatibility` | Cohere API 的基础 URL。 |
| `KAESO_PROVIDERS_OLLAMA_CLOUD_BASE_URL`<br>`providers.ollama-cloud.base_url` | 文本 | `https://ollama.com` | Ollama Cloud API 的基础 URL。 |
| `KAESO_PROVIDERS_MOONSHOTAI_BASE_URL`<br>`providers.moonshotai.base_url` | 文本 | `https://api.moonshot.ai` | Moonshot API 的基础 URL。 |
| `KAESO_PROVIDERS_ALIBABA_BASE_URL`<br>`providers.alibaba.base_url` | 文本 | `https://ap-southeast-1.maas.qwencloudapi.com/compatible-mode` | QwenCloud API 的基础 URL。 |
| `KAESO_PROVIDERS_CEREBRAS_BASE_URL`<br>`providers.cerebras.base_url` | 文本 | `https://api.cerebras.ai` | Cerebras API 的基础 URL。 |
| `KAESO_PROVIDERS_ZAI_BASE_URL`<br>`providers.zai.base_url` | 文本 | `https://api.z.ai/api/anthropic` | Z.ai API 的基础 URL。 |
| `KAESO_PROVIDERS_MINIMAX_BASE_URL`<br>`providers.minimax.base_url` | 文本 | `https://api.minimax.io/anthropic` | MiniMax API 的基础 URL。 |
| `KAESO_PROVIDERS_ELEVENLABS_BASE_URL`<br>`providers.elevenlabs.base_url` | 文本 | `https://api.elevenlabs.io` | ElevenLabs API 的基础 URL。 |
| `KAESO_PROVIDERS_GOOGLE_BASE_URL`<br>`providers.google.base_url` | 文本 | `https://generativelanguage.googleapis.com` | Google AI Studio API 的基础 URL。 |
| `KAESO_PROVIDERS_GEMINI_AGENT_PLATFORM_BASE_URL`<br>`providers.gemini-agent-platform.base_url` | 文本 | `https://aiplatform.googleapis.com` | Gemini Enterprise Agent Platform API 的基础 URL。 |
| `KAESO_PROVIDERS_FIREWORKS_AI_BASE_URL`<br>`providers.fireworks-ai.base_url` | 文本 | `https://api.fireworks.ai/inference` | Fireworks AI API 的基础 URL。 |
| `KAESO_PROVIDERS_NEBIUS_BASE_URL`<br>`providers.nebius.base_url` | 文本 | `https://api.tokenfactory.nebius.com` | Nebius Token Factory API 的基础 URL。 |
| `KAESO_PROVIDERS_SAMBANOVA_BASE_URL`<br>`providers.sambanova.base_url` | 文本 | `https://api.sambanova.ai` | SambaNova API 的基础 URL。 |
| `KAESO_PROVIDERS_SCALEWAY_BASE_URL`<br>`providers.scaleway.base_url` | 文本 | `https://api.scaleway.ai` | Scaleway API 的基础 URL。 |
| `KAESO_PROVIDERS_HUGGINGFACE_BASE_URL`<br>`providers.huggingface.base_url` | 文本 | `https://router.huggingface.co` | Hugging Face API 的基础 URL。 |
| `KAESO_PROVIDERS_NVIDIA_BASE_URL`<br>`providers.nvidia.base_url` | 文本 | `https://integrate.api.nvidia.com` | NVIDIA API 的基础 URL。 |
| `KAESO_PROVIDERS_BASETEN_BASE_URL`<br>`providers.baseten.base_url` | 文本 | `https://inference.baseten.co` | Baseten API 的基础 URL。 |
| `KAESO_PROVIDERS_SILICONFLOW_BASE_URL`<br>`providers.siliconflow.base_url` | 文本 | `https://api.siliconflow.com` | SiliconFlow API 的基础 URL。 |
| `KAESO_PROVIDERS_STANDARDCOMPUTE_BASE_URL`<br>`providers.standardcompute.base_url` | 文本 | `https://api.stdcmpt.com` | Standard Compute API 的基础 URL。 |
| `KAESO_PROVIDERS_CLOUDFLARE_AI_GATEWAY_BASE_URL`<br>`providers.cloudflare-ai-gateway.base_url` | 文本 | `https://api.cloudflare.com` | Cloudflare AI Gateway API 的基础 URL。 |
| `KAESO_PROVIDERS_PERPLEXITY_BASE_URL`<br>`providers.perplexity.base_url` | 文本 | `https://api.perplexity.ai` | Perplexity API 的基础 URL。 |
| `KAESO_PROVIDERS_TYPESAFE_BASE_URL`<br>`providers.typesafe.base_url` | 文本 | `https://api.typesafe.ai` | TypeSafe API 的基础 URL。 |
| `KAESO_PROVIDERS_DEEPINFRA_BASE_URL`<br>`providers.deepinfra.base_url` | 文本 | `https://api.deepinfra.com` | DeepInfra API 的基础 URL。 |
| `KAESO_PROVIDERS_UPSTAGE_BASE_URL`<br>`providers.upstage.base_url` | 文本 | `https://api.upstage.ai` | Upstage API 的基础 URL。 |
| `KAESO_PROVIDERS_IONOS_BASE_URL`<br>`providers.ionos.base_url` | 文本 | `https://openai.inference.de-txl.ionos.com` | IONOS AI Model Hub API 的基础 URL。 |
| `KAESO_PROVIDERS_NOVITA_AI_BASE_URL`<br>`providers.novita-ai.base_url` | 文本 | `https://api.novita.ai/openai` | Novita AI API 的基础 URL。 |
| `KAESO_PROVIDERS_VOLCENGINE_BASE_URL`<br>`providers.volcengine.base_url` | 文本 | `https://ark.cn-beijing.volces.com/api/v3` | Volcengine Ark API 的基础 URL。 |
| `KAESO_PROVIDERS_OVHCLOUD_BASE_URL`<br>`providers.ovhcloud.base_url` | 文本 | `https://oai.endpoints.kepler.ai.cloud.ovh.net` | OVHcloud AI Endpoints API 的基础 URL。 |
| `KAESO_PROVIDERS_STEPFUN_AI_BASE_URL`<br>`providers.stepfun-ai.base_url` | 文本 | `https://api.stepfun.ai` | StepFun API 的基础 URL。 |
| `KAESO_PROVIDERS_TENCENT_TOKENHUB_BASE_URL`<br>`providers.tencent-tokenhub.base_url` | 文本 | `https://tokenhub.tencentmaas.com` | Tencent TokenHub API 的基础 URL。 |
| `KAESO_PROVIDERS_VENICE_BASE_URL`<br>`providers.venice.base_url` | 文本 | `https://api.venice.ai/api` | Venice API 的基础 URL。 |
| `KAESO_PROVIDERS_AMAZON_BEDROCK_BASE_URL`<br>`providers.amazon-bedrock.base_url` | 文本 | `https://bedrock-runtime.us-east-1.amazonaws.com` | Amazon Bedrock API 的基础 URL。 |
| `KAESO_PROVIDERS_AZURE_BASE_URL`<br>`providers.azure.base_url` | 文本 | `https://openai.azure.com` | Kaeso 将每个 Azure 请求发往此处，而不是密钥所属资源的端点，例如 Azure 前面的 API 网关；保持默认值时不使用。 |
| `KAESO_PROVIDERS_VOYAGE_BASE_URL`<br>`providers.voyage.base_url` | 文本 | `https://ai.mongodb.com` | Voyage AI API 的基础 URL。 |
| `KAESO_PROVIDERS_JINA_BASE_URL`<br>`providers.jina.base_url` | 文本 | `https://api.jina.ai` | Jina AI API 的基础 URL。 |
| `KAESO_PROVIDERS_FAL_BASE_URL`<br>`providers.fal.base_url` | 文本 | `https://queue.fal.run` | fal API 的基础 URL。 |
| `KAESO_PROVIDERS_REPLICATE_BASE_URL`<br>`providers.replicate.base_url` | 文本 | `https://api.replicate.com` | Replicate API 的基础 URL。 |
| `KAESO_PROVIDERS_DEEPGRAM_BASE_URL`<br>`providers.deepgram.base_url` | 文本 | `https://api.deepgram.com` | Deepgram API 的基础 URL。 |
| `KAESO_PROVIDERS_CARTESIA_BASE_URL`<br>`providers.cartesia.base_url` | 文本 | `https://api.cartesia.ai` | Cartesia API 的基础 URL。 |
| `KAESO_PROVIDERS_QIANFAN_BASE_URL`<br>`providers.qianfan.base_url` | 文本 | `https://qianfan.baidubce.com/v2` | Baidu Qianfan API 的基础 URL。 |
| `KAESO_PROVIDERS_ASSEMBLYAI_BASE_URL`<br>`providers.assemblyai.base_url` | 文本 | `https://sync.assemblyai.com` | AssemblyAI API 的基础 URL。 |
| `KAESO_AWS_AMBIENT_CREDENTIALS`<br>`aws.ambient_credentials` | 布尔 | `false` | 允许实例管理员添加以网关自身 AWS 身份登录的 Amazon Bedrock 密钥：其 `AWS_*` 环境、Web 身份令牌、ECS 或 EKS 容器角色或 EC2 实例角色，可选再代入另一个角色。默认关闭，因为这样的密钥会让组织使用网关的角色。 |
| `KAESO_UPSTREAM_CONNECT_TIMEOUT`<br>`upstream.connect_timeout` | 文本 | `10s` | 连接服务商的时间，含 TCP 和 TLS；最多 24h。 |
| `KAESO_UPSTREAM_REQUEST_TIMEOUT`<br>`upstream.request_timeout` | 文本 | `600s` | 非流式服务商请求的总时间；最多 24h。 |
| `KAESO_UPSTREAM_FIRST_BYTE_TIMEOUT`<br>`upstream.first_byte_timeout` | 文本 | `60s` | 流式：等待服务商第一个字节的时间；最多 24h。 |
| `KAESO_UPSTREAM_STREAM_IDLE_TIMEOUT`<br>`upstream.stream_idle_timeout` | 文本 | `300s` | 流式：两个数据块之间的最长静默时间；最多 24h。 |

项目目录中的模型可以设置自己的超时（[模型和别名](../console/models-and-aliases.md)），请求也可以用 `kaeso-timeout` 缩短超时（[超时](../api/model-api.md#超时)）。

当网关的环境设置了代理时，网关会通过 `HTTPS_PROXY`（`http` 基础 URL 用 `HTTP_PROXY`，或 `ALL_PROXY`）中的代理调用服务商，`NO_PROXY` 中的主机除外。代理能看到 `http` 调用中的服务商密钥，因此通过代理时请使用 `https` 基础 URL。自定义服务商除外：网关直接调用它们（[自定义服务商](#自定义服务商)）。

### 自定义服务商

| 变量<br>TOML 键 | 类型 | 默认值 | 作用 |
| --- | --- | --- | --- |
| `KAESO_CUSTOM_PROVIDERS_ENABLED`<br>`custom_providers.enabled` | bool | `true` | 允许组织管理员添加自己的服务商，例如自托管的 vLLM 或内部代理（[自定义服务商](../console/custom-providers.md)）。设为 `false` 时，拒绝发往已添加服务商的请求，但保留这些服务商。 |
| `KAESO_CUSTOM_PROVIDERS_ALLOWED_NETWORKS`<br>`custom_providers.allowed_networks` | text | — | 自定义服务商可以访问的私有、环回或其他非公网网络，以逗号分隔，例如 `10.0.0.0/8` 或 `127.0.0.1/32`。明文 `http` 只能访问这些网络。 |

自定义服务商的基础 URL 由组织管理员选择，因此网关会把关它连接的目标。每次连接时，网关都会解析主机名并检查每个地址。它会拒绝私有、环回、链路本地和云元数据地址，除非 `KAESO_CUSTOM_PROVIDERS_ALLOWED_NETWORKS` 列出了它们所在的网络。主机名之后解析到其他地址时，会在下一次连接时重新检查。链路本地和云元数据地址（例如 `169.254.169.254`）即使被列出的网络覆盖，也始终会被拒绝。

### MCP 服务器

| 变量<br>TOML 键 | 类型 | 默认值 | 作用 |
| --- | --- | --- | --- |
| `KAESO_MCP_SERVERS_ALLOWED_NETWORKS`<br>`mcp_servers.allowed_networks` | text | — | 可以访问 MCP 服务器的私有、环回或其他非公网网络，以逗号分隔，例如 `10.0.0.0/8`。明文 `http` 只能访问这些网络。 |
| `KAESO_MCP_SERVERS_SYNC_INTERVAL`<br>`mcp_servers.sync_interval` | text | `15m` | 网关向每个 MCP 服务器查询其工具的频率，用于发现新增、变更和移除的工具。至少一分钟：更短的间隔会让网关在启动时停止。 |
| `KAESO_MCP_PORTAL_RESPONSE_LIMIT`<br>`mcp_portal.response_limit` | text | `4MiB` | 项目的 MCP 门户为一次工具调用转发的最大回答。更大的回答会以错误结束调用。 |
| `KAESO_MCP_PORTAL_CALL_TIMEOUT`<br>`mcp_portal.call_timeout` | text | `60s` | 项目的 MCP 门户等待 MCP 服务器完成一次工具调用的时长。1s 到 1h。 |

MCP 服务器的地址由组织管理员选择，因此网关会像对待自定义服务商一样把关：每次连接（包括登录和元数据请求）都会在 DNS 解析后检查，私有、环回、链路本地和云元数据地址都会被拒绝，除非 `KAESO_MCP_SERVERS_ALLOWED_NETWORKS` 列出了它们所在的网络。网关从不跟随重定向。链路本地和云元数据地址即使被列出的网络覆盖，也始终会被拒绝。

网关也不会跟随自定义服务商的重定向，并且调用它时不经过 `HTTPS_PROXY` 中的代理，因为代理会绕过这些检查自行解析主机名。只有当每位组织管理员都可以通过网关访问某个网络中的服务器时，才允许该网络。若 vLLM 与网关容器位于同一主机上，请列出 Docker 网络，例如 `172.16.0.0/12`。

### Webhook

| 变量<br>TOML 键 | 类型 | 默认值 | 作用 |
| --- | --- | --- | --- |
| `KAESO_WEBHOOKS_ALLOWED_NETWORKS`<br>`webhooks.allowed_networks` | 文本 | — | 以逗号分隔的私有、回环或其他非公网网络，[Webhook](../console/webhooks.md) 可以通过 `http` 或 `https` 向其投递，例如 `10.20.0.0/16`。其他 Webhook 需要公网 `https` 地址。 |

Webhook 的地址由组织管理员选择，因此网关会像对待 MCP 服务器地址一样保护它：每个连接都在 DNS 解析后检查，私有、回环、链路本地和云元数据地址会被拒绝，除非列出的网络涵盖它们；即便如此，链路本地和云元数据地址仍会被拒绝。投递不经过 `HTTPS_PROXY` 中的代理，也不跟随重定向。

### 防护规则

| 变量<br>TOML 键 | 类型 | 默认值 | 作用 |
| --- | --- | --- | --- |
| `KAESO_GUARDRAILS_ALLOWED_NETWORKS`<br>`guardrails.allowed_networks` | text | — | 以逗号分隔的私有、回环或其他非公共网络，[防护规则](../console/guardrails.md)可以在这些网络中被访问，例如 `10.0.0.0/8`。纯 `http` 只能访问这些网络。 |

防护规则的地址由组织管理员选择，因此网关会像对待 MCP 服务器的地址一样保护它：每个连接都会在 DNS 解析后检查，私有、回环、链路本地和云元数据地址会被拒绝，除非 `KAESO_GUARDRAILS_ALLOWED_NETWORKS` 列出了其网络；重定向从不跟随。

### 发往应用的流

| 变量<br>TOML 键 | 类型 | 默认值 | 作用 |
| --- | --- | --- | --- |
| `KAESO_STREAMS_KEEPALIVE_INTERVAL`<br>`streams.keepalive_interval` | 文本 | `15s` | 流在这段时间内没有输出时，写入一条保活消息，让代理保持连接（[长时间的流](domains-and-tls.md#长时间的流)）。`0s` 关闭这类保活；代替应用格式无法显示的内容而写入的保活仍会发送（[流式传输](../api/model-api.md#流式传输)）。否则为 1s 到 300s。 |
| `KAESO_STREAMS_MAX_DURATION`<br>`streams.max_duration` | 文本 | `0s` | 流式回复最长可运行的时间，超时后网关以错误事件结束它。`0s` 表示不限制。 |
| `KAESO_STREAMS_MAX_BYTES`<br>`streams.max_bytes` | 文本 | `0` | 流式回复最多可写给应用的字节数，例如 `64MiB`，超出后网关以错误事件结束它。`0` 表示不限制。 |

### 推理连续性

| 变量<br>TOML 键 | 类型 | 默认值 | 作用 |
| --- | --- | --- | --- |
| `KAESO_CONTINUITY_REASONING_TTL`<br>`continuity.reasoning_ttl` | 文本 | `1h` | 当 OpenAI Chat Completions 应用或 Gemini 应用调用的模型使用另一种格式时，网关保留该模型在工具调用前的推理内容的时间。对于未发送 `store: false` 的 OpenAI Responses 应用，网关保留工具调用前的推理，并在项目允许在服务商处存储回复时保留文本。用主密钥加密保存，只返还给使用同一 API 密钥的请求。`0s` 关闭此功能；否则为 1m 到 24h。 |

[格式转换](../concepts/format-translation.md#chat-completions)说明了网关如何保存这段推理。

### 响应缓存

| 变量<br>TOML 键 | 类型 | 默认值 | 作用 |
| --- | --- | --- | --- |
| `KAESO_RESPONSE_CACHE_ENABLED`<br>`response_cache.enabled` | bool | `true` | 允许项目开启[响应缓存](../console/response-cache.md)。设为 `false` 时，所有项目都无法开启，也不存储任何内容。 |
| `KAESO_RESPONSE_CACHE_MAX_ENTRY_SIZE`<br>`response_cache.max_entry_size` | 文本 | `1MiB` | 缓存保留的回复的上限。更大的回复仍会返回，但不会缓存。 |
| `KAESO_RESPONSE_CACHE_MEMORY_SHARE`<br>`response_cache.memory_share` | 整数 | `50` | 占 Valkey `maxmemory` 的百分比，超过后缓存不再存储新回复，以便限额计数器始终有空间；1 到 90。Valkey 未设置 `maxmemory` 时忽略。 |

缓存的回复保存在 Valkey 中，直到其项目设置的时长用完。随附的 Valkey 在写满时会拒绝写入，因此在调高该比例之前，请先用 `VALKEY_MAXMEMORY` 为它分配更多内存。

### 请求体与响应体

| 变量<br>TOML 键 | 类型 | 默认值 | 作用 |
| --- | --- | --- | --- |
| `KAESO_BODY_LIMITS_MODEL_API`<br>`body_limits.model_api` | 文本 | `32MiB` | 模型 API 和 Playground 聊天请求的请求体上限。它与 Anthropic 32 MB 的请求上限一致，可容纳带图片和文档的长智能体对话；如需降低每个请求占用的内存，请调低此值。以 `Content-Encoding: gzip` 或 `zstd` 发送的请求体按解压后的大小计算，此上限与图片和音频上限都是如此。 |
| `KAESO_BODY_LIMITS_IMAGES`<br>`body_limits.images` | 文本 | `64MiB` | 图片端点和 Playground 图片请求的最大请求体，包括上传文件。OpenAI 一次编辑最多接受 16 张、每张 50 MB 的图片；如需大文件上传可调高此值，但要考虑每个请求占用的内存，因为上传内容在翻译期间会保留在内存中。 |
| `KAESO_BODY_LIMITS_AUDIO`<br>`body_limits.audio` | 文本 | `26MiB` | 转写和翻译端点、Playground 的转写以及发往 ElevenLabs 端点的每次上传（例如语音转文本和变声）的最大请求体，包括上传文件。OpenAI 接受最大 25 MB 的音频文件；如服务商接受更大的文件（例如 Groq 付费层的 100 MB），可调高此值，但要注意上传内容在翻译期间会保留在内存中。 |
| `KAESO_BODY_LIMITS_DECISIONS`<br>`body_limits.decisions` | 文本 | `64MiB` | 决策端点 `/v1/decisions`、`/v1/systemone` 和 `/v1beta/decisions` 的最大请求体，包括图片。Gemini 接受最多 100 MB 的内嵌媒体，TypeSafe 接受 32 MiB；请求体在翻译期间会保留在内存中。 |
| `KAESO_BODY_LIMITS_IN_FLIGHT`<br>`body_limits.in_flight` | 文本 | `512MiB` | 模型 API 和 Playground 同时翻译请求时可使用的内存，根据收到的每个请求体及其消息、内容块和工具估算。请求在解码和编码期间占用其估算值，之后直到结束只保留仍在使用的部分：解码后的请求及其消息、内容块、工具和 Token ID，在仍可能请服务商统计其输入 Token 期间再保留一份副本，在服务商响应之前发送给它的请求体，以及在记录内容时，为其日志条目再计入一次请求体的大小。一个密钥最多占用四分之一，更大的请求占用这四分之一。10 秒内仍无空间的请求会得到 503 和 `Retry-After: 10`，Anthropic 格式下为 529。提供商的响应另有同样大小的内存：完整读取的响应，或正在到达的流，在其请求结束前占用其大小的四倍。10 秒内找不到空间的响应会收到 503，占用超过全部内存的流会以错误事件结束。 |
| `KAESO_BODY_LIMITS_PLATFORM_API`<br>`body_limits.platform_api` | 文本 | `1MiB` | Platform API 请求体的上限，包括 Playground 的语音、音效、音乐和视频提示词；其聊天、图片和转写请求采用模型 API 的上限。 |
| `KAESO_BODY_LIMITS_PROVIDER_RESPONSE`<br>`body_limits.provider_response` | 文本 | `128MiB` | 网关从服务商读取的非流式响应体的上限。超出时请求以 502 失败。 |

### 请求日志

| 变量<br>TOML 键 | 类型 | 默认值 | 作用 |
| --- | --- | --- | --- |
| `KAESO_LOGS_BUFFER_SIZE`<br>`logs.buffer_size` | 文本 | `256MiB` | 等待写入 ClickHouse 的请求日志行所占内存。超出时丢弃最旧的行。 |
| `KAESO_LOGS_FLUSH_INTERVAL`<br>`logs.flush_interval` | 文本 | `1s` | 网关把等待中的行写入 ClickHouse 的间隔。 |
| `KAESO_LOGS_FLUSH_ROWS`<br>`logs.flush_rows` | 整数 | `5000` | 等待的行数达到此值时立即写入，至少为 1。 |

### 用量暂存区

| 变量<br>TOML 键 | 类型 | 默认值 | 作用 |
| --- | --- | --- | --- |
| `KAESO_USAGE_SPOOL_DIR`<br>`usage.spool_dir` | 文本 | `/var/lib/kaeso/spool` | 网关在此文件夹中记录尚未写入 PostgreSQL 的用量，供它停止或被终止后启动的下一个网关使用：一个绝对路径，或 `off`。 |

网关每 10 秒把统计到的用量写入 PostgreSQL，开始停止后改为每秒一次。在此之前，每个请求的用量还会在 50 毫秒内写入此文件夹中的日志并同步到磁盘，日志位于网关自己的文件夹中，网关运行期间一直锁定该文件夹。停止的最后阶段，它与请求日志的最后一次写入同时进行，最多再尝试写入 PostgreSQL 10 秒。届时 PostgreSQL 仍未接收的用量（因为无法连接或写入冲突）会留在日志中。被 `SIGKILL` 或因内存耗尽而终止的网关同样会留下日志，最多丢失最后 50 毫秒的用量。下一个使用该文件夹启动的网关会在后台写入已不再运行的网关留下的用量，并删除它们的日志；仍在运行的网关的日志不会被动用。PostgreSQL 会把每次用量写入的 ID 保留 30 天，因此两个网关都写入的用量，或者网关在停止前刚写入的用量，只计一次。PostgreSQL 无法连接期间，其间统计到的用量作为一次写入等待，因此日志随使用中的项目、密钥和模型数量增长，而不是随请求数量增长。

| 模板 | 暂存区 |
| --- | --- |
| Compose 包、Coolify、Dokploy、CapRover | 卷 `kaeso_gateway_spool`（CapRover：`<app>-gateway-spool`），由所有网关共享 |
| [Kubernetes](platforms/kubernetes.md#用量暂存区) | Pod 自己的文件夹，除非 `gateway.usageSpool.existingClaim` 指定了一个 claim |
| AWS、Google Cloud、Fly.io、Render、Railway、DigitalOcean | `off`：这些平台上没有比实例存活更久的磁盘。挂载一个卷并把文件夹指向它即可开启 |

暂存区关闭，或网关无法写入该文件夹时，停止的最后阶段 PostgreSQL 仍未接收的用量会丢失，被终止的网关最多丢失最后 10 秒的用量。网关会在日志中记录行数，并计入 `kaeso_usage_rows_dropped_total`；无法写入该文件夹的网关会在每次启动时在日志中说明（[指标](monitoring.md#指标)）。暂存文件包含带项目、密钥和成员 ID 的用量计数，从不包含请求内容。

### 追踪

网关可以把每个模型请求和 MCP 工具调用的追踪发送到 OpenTelemetry collector（[追踪](monitoring.md#追踪)）。

| 变量<br>TOML 键 | 类型 | 默认值 | 作用 |
| --- | --- | --- | --- |
| `KAESO_OTEL_ENDPOINT`<br>`otel.endpoint` | 文本 | — | collector 的 OTLP/HTTP 地址，例如 `http://otel-collector:4318`。网关把 JSON 发送到其 `/v1/traces`；地址本身以 `/v1/traces` 结尾时则直接发送到该地址；设置了 `HTTPS_PROXY` 时经由其中的代理。未设置或为空时不发送追踪。 |
| `KAESO_OTEL_HEADERS`<br>`otel.headers` | 文本，机密 | — | 发给 collector 的请求头，格式为以逗号分隔的 `name=value` 对，例如 `authorization=Bearer%20<token>`。值可以采用百分号编码，与 `OTEL_EXPORTER_OTLP_HEADERS` 相同。 |
| `KAESO_OTEL_SERVICE_NAME`<br>`otel.service_name` | 文本 | `kaeso-gateway` | 追踪的 `service.name`。 |
| `KAESO_OTEL_CONTENT`<br>`otel.content` | 布尔 | `false` | 在追踪中加入提示词和回复，仅限请求日志保留其内容的请求。图片、音频和文件从不导出。 |
| `KAESO_OTEL_SAMPLE_RATIO`<br>`otel.sample_ratio` | 文本 | `1.0` | 没有 `traceparent` 的请求中被追踪的比例，取值 `0` 到 `1`。带有它的请求遵循应用的选择。 |
| `KAESO_OTEL_BUFFER_SIZE`<br>`otel.buffer_size` | 整数 | `20000` | 等待发送给 collector 的 span 数量上限，至少为 1。超出时丢弃最旧的。 |
| `KAESO_OTEL_FLUSH_INTERVAL`<br>`otel.flush_interval` | 文本 | `5s` | 网关发送等待中 span 的间隔，取值 `100ms` 到 `5m`。凑满 512 个的批次会立即发送。 |

### 实例默认值

这些设置只用于初始化新实例。之后由实例管理员在**实例** › **常规**中修改，保留期在**实例** › **日志记录**中修改，也可以通过 Platform API 修改。保存的值优先。

| 变量<br>TOML 键 | 类型 | 默认值 | 作用 |
| --- | --- | --- | --- |
| `KAESO_INSTANCE_ORG_CREATION`<br>`instance.org_creation` | 文本 | `instance_admins` | 谁可以创建组织：`instance_admins` 或 `everyone`。 |
| `KAESO_INSTANCE_ACCOUNT_CREATION`<br>`instance.account_creation` | 文本 | `invitation_only` | 谁可以不经邀请创建账户：`invitation_only` 或 `everyone`。 |
| `KAESO_INSTANCE_METADATA_RETENTION_DAYS`<br>`instance.metadata_retention_days` | 整数 | `90` | 新组织保留请求日志元数据的天数，至少为 1，且不超过下面的上限。 |
| `KAESO_INSTANCE_CONTENT_RETENTION_DAYS`<br>`instance.content_retention_days` | 整数 | `30` | 新组织保留请求日志内容的天数，至少为 1，且不长于元数据。 |
| `KAESO_INSTANCE_MAX_METADATA_RETENTION_DAYS`<br>`instance.max_metadata_retention_days` | 整数 | `3650` | 组织可选择的最长元数据保留期，最多 36500 天。 |
| `KAESO_INSTANCE_MAX_CONTENT_RETENTION_DAYS`<br>`instance.max_content_retention_days` | 整数 | `3650` | 组织可选择的最长内容保留期，最多 36500 天。 |
| `KAESO_INSTANCE_ORG_DELETION`<br>`instance.org_deletion` | 布尔 | `true` | 是否可以删除组织。 |
| `KAESO_INSTANCE_ORG_DELETION_GRACE_DAYS`<br>`instance.org_deletion_grace_days` | 整数 | `7` | 已删除的组织在被永久移除前保持可恢复和只读的天数，1 到 90。 |
| `KAESO_INSTANCE_TIMEZONE`<br>`instance.timezone` | 文本 | `UTC` | 新安装的 IANA 时区，例如 `Europe/Berlin`：控制台以该时区显示所有时间，更新窗口也遵循该时区。设置页面会将其设为第一位用户的时区；实例管理员之后可在实例设置中更改。 |

在控制台中，实例管理员还可以只允许特定邮箱域名的用户创建账户和组织。

### 日志

| 变量<br>TOML 键 | 类型 | 默认值 | 作用 |
| --- | --- | --- | --- |
| `KAESO_LOG_LEVEL`<br>`log.level` | 文本 | `info,sqlx=warn` | 日志级别或过滤器，例如 `info` 或 `info,kaeso_server=debug`。 |
| `KAESO_LOG_FORMAT`<br>`log.format` | 文本 | `json` | `json` 输出结构化日志，`text` 用于开发。 |

## 服务商设置

每个服务商都有以其 ID 命名的设置：TOML 键 `providers.<id>.<field>` 和变量 `KAESO_PROVIDERS_<ID>_<FIELD>`，其中 ID 为大写，每个 `-` 换成 `_`。Kaeso 调用的每个服务商都只有一个字段 `base_url`（[服务商调用](#服务商调用)）。基础 URL 只改变请求的去向，不改变目录：模型和价格仍是 KPMR 中该服务商默认地域的。因此，指向其他地域的服务商（例如 QwenCloud 的中国地域，KPMR 中为 `alibaba-cn`，或贵 10% 的 xAI 美国端点）的费用和预算仍按默认地域的价格计算。请将该地域的价格设为所用模型的[覆盖值](../console/models-and-aliases.md#更改模型的参数)。对于 Gemini Enterprise Agent Platform，默认值会在各服务账号密钥所选位置自己的主机上调用；其他任何基础 URL（例如 Private Service Connect 端点）都会原样用于所有位置。对于 Amazon Bedrock，默认值会在各密钥所选区域自己的运行时主机上调用；其他任何基础 URL（例如 VPC 端点）都会原样用于所有区域。

服务商 ID 由小写字母和数字组成，中间用单个连字符分隔。ID 不符合此规则、或指向 Kaeso 不调用的服务商的变量或表，会让网关在启动时停止。错误消息会指明它，并列出所有服务商。

## API 密钥限流

网关在 Valkey 中按客户端地址统计 API 密钥和智能体访问令牌查找失败的次数，涵盖两个 API 和 [MCP 服务器](../api/mcp.md)，防止猜测密钥的客户端让 PostgreSQL 一直忙碌。在 `KAESO_KEY_FAILURES_WINDOW` 内失败达到 `KAESO_KEY_FAILURES_PER_ADDRESS` 次后，该地址在窗口结束前被封锁。此后来自该地址、且不在内存中的每个密钥，以及每个访问令牌，都会收到 429 和 `Retry-After`，格式与所调用的 API 一致。

- 只有格式正确但不匹配任何密钥的值才计数。格式错误的值、已停用或已过期的密钥，以及 30 秒内重复出现的未知密钥都不计数。
- 有效密钥从不计数。本实例在过去 30 秒内用过的密钥，即使来自被封锁的地址也能使用；其他有效密钥需要等窗口结束。
- IPv6 地址按 /64 计数。
- 在代理后面时，只有当代理位于 `KAESO_TRUSTED_PROXIES` 中，客户端地址才取自 `X-Forwarded-For`。否则所有客户端共用代理的额度。
- Docker Desktop、Colima 和 rootless Docker 通过它们自己的代理转发发布的端口。因此 Caddy 看到的所有客户端都是同一个地址，所有客户端共用一份额度。如果需要按客户端限制，请在使用 root 网络模式的 Docker Engine 上运行 Kaeso。
- Valkey 无法访问期间，失败不计数。

每次封锁都会让 `kaeso_key_failure_blocks_total` 增加，并记录带有该地址的日志 `too many failed API key lookups from one address`（[健康状态和指标](monitoring.md)）。

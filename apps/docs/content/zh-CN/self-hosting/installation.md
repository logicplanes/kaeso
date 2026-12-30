---
title: 安装
description: 手动安装 Kaeso 或安装指定版本、在自己的电脑上试用、修改其服务、运行其命令以及移除它。
order: 3
---

[快速开始](../get-started/quick-start.md)用一条命令在服务器上安装最新版本。本页介绍这条命令执行的每个步骤、可以换一种做法的地方，以及在实例上运行的命令。

只需要命令？[`kaeso`](../cli/install.md) 可以单独安装在任何电脑上，无需服务器和 Docker，并可用于您能访问的每个 Kaeso。

## 安装脚本

快速开始会带上您的域名运行安装脚本：

```bash
curl -fsSL https://kaeso.app/install.sh | sh -s -- --domain kaeso.example.com
```

它依次执行以下步骤，某一步失败时会停下并说明要修复什么：

1. 如果 Docker Desktop、OrbStack 或 Colima 已安装但处于停止状态，它会启动它们。在 Linux 上，如果缺少 Docker Engine，它会提议安装。
2. 检查您的域名是否有 DNS 记录。
3. 创建一个只有您能读取的 `kaeso` 文件夹，并把最新版本的 `compose.yaml` 下载到其中。
4. 写入包含您的域名和随机密码的 `.env`，并创建主密钥。
5. 启动所有服务，然后检查 Kaeso 是否响应；没有响应时以错误结束。如果 Kaeso 有响应，但您的域名还无法访问它，脚本会说明原因是 DNS、防火墙还是证书，以及如何检查。
6. 输出设置链接；在您自己的电脑上运行时，还会在浏览器中打开它。

以下选项可以改变它的行为：

| 选项 | 作用 |
| --- | --- |
| `--domain <domain>` | Kaeso 应答的域名，默认为 `localhost`。像 `:80` 这样的端口会在[另一个代理](domains-and-tls.md)后面提供纯 HTTP |
| `--public-url <url>` | 用户打开的地址，当它不是 `https://` 加域名时使用 |
| `--dir <folder>` | 安装到这个文件夹，而不是 `./kaeso` |
| `--version <version>` | 安装最新稳定版以外的版本（[安装指定版本](#安装指定版本)） |
| `--install-docker` | 在 Linux 上直接安装 Docker Engine，不再询问 |
| `--no-open` | 不在浏览器中打开设置链接 |
| `--no-setup-link` | 不在输出中显示设置链接，以免被保存输出的日志记录下来 |
| `--no-updater` | 不开启[更新器](upgrades.md#更新器)，Kaeso 只能手动更新；如果实例已开启更新器，则将其关闭 |
| `--updater` | 在使用 `--no-updater` 之后重新开启更新器 |
| `--update` | 更新现有实例（[升级](upgrades.md)） |

在实例文件夹中再次运行安装脚本即可重新启动 Kaeso。它会保留设置、主密钥和您对更新器的选择，并在启动 Kaeso 之前让网关检查设置。它不会采用不同的域名、地址或版本，而会说明如何更改。一台机器只运行一个 Kaeso，因此安装脚本会拒绝在其他文件夹中进行第二次安装。

安装脚本会开启更新器，这样新版本会在[更新窗口](upgrades.md#更新窗口)内自行安装，默认每天 03:00，可在 **设置** › **实例** › **更新** 中更改，您也可以在那里选择自行安装每个版本。在您[添加 SMTP 服务器](email.md)之前，网关不发送邮件，因此登录链接和邀请不会送达任何人。安装脚本会在最后说明这一点；在此之前，请[在服务器上打印链接](email.md#打印链接代替邮件)。

## 手动安装

[安装脚本](#安装脚本)会替您完成这些步骤。自己执行它们，可以边做边选择文件夹、密码和邮件设置。

### 下载 Compose 文件

每个版本都会发布一个 `compose.yaml`，其中按版本和摘要固定了该版本的镜像。把它下载到一个只有您能读取的新文件夹中：

```bash
mkdir -m 700 kaeso && cd kaeso
curl -fsSLO \
  https://github.com/logicplanes/kaeso/releases/latest/download/compose.yaml
```

### 写入设置

创建 `.env`，写入您的域名和四个随机密码。`umask 077` 让它以及您之后在这个 shell 中创建的每个文件都只有您自己可读：

```bash
umask 077
cat > .env <<EOF
KAESO_DOMAIN=kaeso.example.com
POSTGRES_PASSWORD=$(openssl rand -hex 24)
POSTGRES_SUPERUSER_PASSWORD=$(openssl rand -hex 24)
CLICKHOUSE_PASSWORD=$(openssl rand -hex 24)
VALKEY_PASSWORD=$(openssl rand -hex 24)
EOF
```

网关通过电子邮件发送登录链接、邀请和提醒，没有发信途径就不会启动。添加您的 SMTP 服务器。除非[另行设置](../self-hosting/email.md)，Kaeso 通过 587 端口和 STARTTLS 连接它：

```bash
cat >> .env <<'EOF'
KAESO_SMTP_HOST=smtp.example.com
KAESO_SMTP_USER=kaeso
KAESO_SMTP_PASSWORD=…
KAESO_SMTP_FROM="Kaeso <kaeso@example.com>"
EOF
```

没有邮件服务器时，可以让网关只记录邮件来试用 Kaeso。密码登录和设置链接照常可用，但登录链接和邀请不会送达：

```bash
echo KAESO_MAIL_TRANSPORT=log >> .env
```

### 创建主密钥

主密钥用于加密 Kaeso 保存的服务商密钥。将一个主密钥生成到 `master-keys` 中，Compose 会把它作为 Docker secret 交给网关。`--log-driver none` 让密钥不进入 Docker 的容器日志，`umask 077` 让该文件创建时只有您能读取：

```bash
(umask 077 && docker run --rm --log-driver none \
  ghcr.io/logicplanes/kaeso-gateway:{{version}} \
  master-key generate > master-keys)
sudo chown 65532:65532 master-keys && sudo chmod 0400 master-keys
```

网关在容器内以用户 65532 运行，因此该文件归这个用户所有，其他人都无法读取。Docker Desktop 和 Colima 以您的身份读取该文件夹，因此在它们上面只需运行 `chmod 0400 master-keys`。使用 rootless Docker 时，请把文件交给 65532 在主机上映射到的用户。

> [!IMPORTANT]
> 将 `master-keys` 的副本保存在安全的地方，并与数据库备份分开存放。没有它，Kaeso 无法解密已保存的服务商密钥，您只能重新输入。

### 启动 Kaeso

启动所有服务，并等待每个服务都正常运行：

```bash
docker compose up -d --wait
```

首次启动需要一两分钟，期间会下载镜像，网关会准备数据库。每个服务都正常运行后命令才返回；有服务未能正常运行时，命令会给出它的名称。Caddy 在后台申请证书，因此在拿到证书之前，HTTPS 请求可能失败。`docker compose logs caddy` 会显示何时拿到证书，或者为什么拿不到。

## 安装指定版本

安装脚本下载的是最新稳定版本的 `compose.yaml`。要安装其他版本，把版本号交给安装脚本，例如 `--version {{version}}`，或从该版本的标签下载此文件：

```bash
curl -fsSLO \
  https://github.com/logicplanes/kaeso/releases/download/v{{version}}/compose.yaml
```

每个版本还附带两个示例文件：[`env.example`](https://github.com/logicplanes/kaeso/releases/latest/download/env.example) 包含 `.env` 的常用变量，[`kaeso.example.toml`](https://github.com/logicplanes/kaeso/releases/latest/download/kaeso.example.toml) 包含网关的每项设置。

## 在自己的电脑上试用

在 `.env` 中设置 `KAESO_DOMAIN=localhost`，启动 Kaeso 后打开 `https://localhost`。Caddy 用自己的本地证书颁发机构签发证书，浏览器会请您确认一次。如果您电脑上的 80 和 443 端口已被占用，安装脚本会在 `compose.override.yaml` 中把 Caddy 移到第一组空闲端口，例如 9080 和 9443，并把 `KAESO_PUBLIC_URL` 设为 `https://localhost:9443`。没有邮件服务器时，再设置 `KAESO_MAIL_TRANSPORT=log`（[邮件](email.md#不用邮件服务器试用-kaeso)）。

curl 和 SDK 不信任 Caddy 的本地证书颁发机构。从容器中复制出它的根证书：

```bash
docker compose cp \
  caddy:/data/caddy/pki/authorities/local/root.crt caddy-root.crt
```

然后把证书交给调用 Kaeso 的客户端：

```bash tab="curl"
curl --cacert caddy-root.crt https://localhost/v1/models \
  -H "Authorization: Bearer $KAESO_API_KEY"
```

```bash tab="Python"
SSL_CERT_FILE=caddy-root.crt python app.py
```

```bash tab="TypeScript"
NODE_EXTRA_CA_CERTS=caddy-root.crt node app.mjs
```

## 修改服务

把您对服务的修改写进 `compose.yaml` 旁边的 `compose.override.yaml`。Compose 会合并这两个文件，而升级只替换 `compose.yaml`，因此您的修改会保留。例如，让网关记录更详细的日志：

```yaml title="compose.override.yaml"
services:
  gateway:
    environment:
      KAESO_LOG_LEVEL: info,kaeso_server=debug
```

用 `docker compose up -d --wait` 应用修改。Compose 只会重建设置有变化的服务。[配置](configuration.md)列出了网关的每项设置。

## 运行公开演示

演示让人们无需安装 Kaeso 就能浏览真实的控制台。先在实例中创建组织、项目和用量数据，再在 `compose.override.yaml` 中将其中一个用户设为演示用户：

```yaml title="compose.override.yaml"
services:
  gateway:
    environment:
      KAESO_AUTH_DEMO_USER: owner@example.com
```

用 `docker compose up -d --wait` 应用该设置。随后每位访客都会以该用户身份直接进入控制台，账户菜单链接到本指南（**安装 Kaeso**）。退出登录的访客会停留在登录页，可通过**浏览演示**重新进入。每位访客在**设置** › **账户** › **会话**中只能看到自己的会话，看不到其他访客的地址或浏览器。实例会拒绝一切更改，并提示这是只读演示；模型 API 和 MCP 处于关闭状态，因此无法通过它发送任何请求。移除该设置即可恢复正常使用。

公开演示通常需要法律声明和隐私政策。在演示用户旁边设置 `KAESO_LEGAL_IMPRINT_URL` 和 `KAESO_LEGAL_PRIVACY_URL`，登录页和账户菜单就会链接这两个页面（[法律页面](configuration.md#法律页面)）。

## 选择请求日志的保存方式

请求日志保存在 ClickHouse 中。`compose.yaml` 自带的 ClickHouse 是推荐的方式：它不需要您做任何事，并把日志保存在同一台服务器上。用量、限额、预算和预算提醒都不依赖它，因为 Kaeso 把用量保存在 PostgreSQL 中。ClickHouse 是所有服务中占用内存最多的（[系统要求](requirements.md#内存和镜像)），因此实例也可以使用您已有的 ClickHouse，或者完全不保存请求日志。

| 请求日志 | `.env` 中的 `KAESO_CLICKHOUSE_URL` | 自带的 `clickhouse` 服务 |
| --- | --- | --- |
| 保存在自带的 ClickHouse 中（默认） | 不设置 | 运行 |
| 保存在您自己的 ClickHouse 中 | 您的 ClickHouse 的 URL | 关闭 |
| 关闭 | 设置为空 | 关闭 |

网关在启动时读取该设置。要恢复默认方式，删除下面的两处修改，然后运行 `docker compose up -d --wait`。

### 关闭请求日志

1. 在 `.env` 中添加值为空的 `KAESO_CLICKHOUSE_URL=`。请保留其中的 `CLICKHOUSE_PASSWORD`：即使自带的 ClickHouse 已关闭，Compose 仍会检查它。
2. 把自带的 ClickHouse 放进一个您从不启用的配置文件（profile），让 Compose 不再启动它：

   ```yaml title="compose.override.yaml"
   services:
     clickhouse:
       profiles: [logs]
   ```

3. 用新设置启动网关，然后删除仍在运行的 ClickHouse 容器。它的卷 `kaeso_clickhouse` 会保留之前的日志，直到您删除它。

   ```bash
   docker compose up -d --wait
   docker compose rm -sf clickhouse
   ```

之后控制台不再显示**请求日志**，组织的**日志记录**页面会说明请求日志已关闭。Platform API 对日志端点返回 `404`，`/readyz` 把 `clickhouse` 报告为 `off`。日志关闭期间处理的请求永远不会被记录，即使之后重新开启日志也是如此。

### 使用您自己的 ClickHouse

网关只需要 ClickHouse 的 HTTP 接口（明文或 TLS），以及一个可以创建数据库及其表的用户。把带有该用户和密码的 URL 写进 `.env`。其中除字母和数字以外的字符都要进行百分号编码：

```bash
KAESO_CLICKHOUSE_URL=https://kaeso:secret@clickhouse.example.com:8443
```

以下语句由 ClickHouse 管理员执行，会创建一个只拥有 Kaeso 所用权限的用户。如果不授予 `CREATE DATABASE`，请先自行创建数据库。`system.parts` 上的权限让控制台能显示请求日志占用的空间。

```sql
CREATE USER kaeso IDENTIFIED BY '<password>';
GRANT SELECT, INSERT, ALTER, CREATE DATABASE, CREATE TABLE, CREATE VIEW, DROP TABLE, DROP VIEW ON kaeso.* TO kaeso;
GRANT SELECT ON system.parts TO kaeso;
```

然后用与[上面](#关闭请求日志)相同的 `compose.override.yaml` 和命令关闭自带的 ClickHouse。网关会创建数据库 `KAESO_CLICKHOUSE_DATABASE`（默认为 `kaeso`），并在其中运行迁移。请像备份您的其他数据一样备份这个 ClickHouse。

## 运行 Kaeso 的命令

网关镜像同时也是 Kaeso 的命令行。在运行中的网关容器里执行命令，命令会使用网关的设置：

```bash
docker compose exec gateway kaeso-instance user reset-2fa owner@example.com
```

`setup-link`、`user sign-in-link`、`user invite-link`、`user password-link` 和 `master-key generate` 会输出机密。请用 `docker compose exec` 运行它们，Docker 不会记录其输出；或者在一次性容器中用 `docker run --rm --log-driver none` 运行。

### 账户和登录

#### `kaeso-instance setup-link`

在实例还没有用户时打印设置链接。链接仅可使用一次，24 小时内有效，新链接会让旧链接失效。

#### `kaeso-instance user list`

列出各个账户的地址、姓名、状态、是否为实例管理员、是否使用双重验证以及创建时间。`--instance-admins` 只列出实例管理员，`--search <text>` 只列出地址或姓名包含该文本的账户。

#### `kaeso-instance user sign-in-link`

`kaeso-instance user sign-in-link <email>`

为有效用户打印一次性登录链接，15 分钟内有效（[重新登录](sign-in.md#重新登录)）。

#### `kaeso-instance user invite-link`

`kaeso-instance user invite-link <email> [--org <org>]`

为尚未答复的邀请打印一个 21 天内有效的新链接，并让之前的链接失效（[打印链接代替邮件](email.md#打印链接代替邮件)）。`--org` 接受组织的 ID；若是加入实例本身的邀请，则为 `none`。

#### `kaeso-instance user password-link`

`kaeso-instance user password-link <email>`

为有效用户打印一次性的新密码设置链接，15 分钟内有效，并让之前的链接失效。

#### `kaeso-instance user reset-2fa`

`kaeso-instance user reset-2fa <email>`

移除用户的双重验证和恢复码，结束其会话并发邮件通知。实例审计日志会记录此操作。

#### `kaeso-instance sso verify-domain`

`kaeso-instance sso verify-domain <domain>`

无需 TXT 记录即可将单点登录的邮箱域名标记为已验证，适用于公共 DNS 无法解析的域名。有多个组织列出该域名时，用 `--org <org>` 指定组织。组织的审计日志会记录此操作。

#### `kaeso-instance sso instance-admins`

`kaeso-instance sso instance-admins <org|none>`

按 `org_…` 这样的 ID 选择其单点登录可管理实例的组织，或用 `none` 不选，适用于没有实例管理员能在控制台中更改它的情况（见[实例管理员](single-sign-on-accounts.md#实例管理员)）。该组织需要已连接单点登录。实例审计日志会记录此操作。

### 主密钥和设置

#### `kaeso-instance master-key generate`

以 `id:base64` 格式打印一个新主密钥。

#### `kaeso-instance master-key rewrap`

用第一个主密钥重新加密已保存的机密，并报告哪些密钥 ID 仍在使用（[轮换主密钥](backups.md#轮换主密钥)）。

#### `kaeso-instance config check`

不连接数据库，检查设置和主密钥：有错误时打印网关会因此停止的错误并以 1 退出，否则列出不对应任何设置的 `KAESO_` 变量（[故障排除](troubleshooting.md#网关不断重启)）。

#### `kaeso-instance mail test`

`kaeso-instance mail test <email>`

用网关的邮件设置发送一封测试邮件，并打印 SMTP 服务器的回复（[发送测试邮件](email.md#发送测试邮件)）。

### 运行网关

#### `kaeso-instance kpmr sync`

像定时同步一样立即从 KPMR 获取模型数据，每个网关都会采用。需要开启 `kpmr.sync`（[KPMR](../kpmr/sync.md#立即同步)）。

#### `kaeso-instance migrate`

运行 PostgreSQL 迁移，请求日志开启时也运行 ClickHouse 迁移，然后退出。

#### `kaeso-instance serve`

运行网关。这是镜像的默认命令。

## 移除 Kaeso

每台机器只运行一个 Kaeso，因此在别处重新安装之前，请先移除现有安装。在安装文件夹中停止 Kaeso，并删除其容器、网络和数据：

```bash
docker compose down -v
```

`-v` 会删除数据库，连同所有用户、密钥、设置和请求日志，以及 Caddy 的证书。不加 `-v` 时，数据会保留在 Docker 中，供同一文件夹中的安装继续使用。之后删除该文件夹；如果保留了数据，请先复制 `master-keys`。

## 下一步

- [配置](configuration.md)：查找每项设置及其所在位置。
- [域名和 TLS](domains-and-tls.md)：获取证书，或在自己的代理后面运行 Kaeso。
- [备份和主密钥](backups.md)：备份数据库并妥善保管主密钥。

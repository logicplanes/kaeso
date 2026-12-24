---
title: 备份和主密钥
description: 备份数据库和主密钥、从备份恢复，以及轮换主密钥。
nav: 备份
order: 12
---

需要备份三样东西（关闭请求日志时为两样），并把主密钥与数据库备份分开存放：

| 内容 | 保存的数据 | 没有备份时 |
| --- | --- | --- |
| PostgreSQL | 用户、组织、项目、密钥、加密的服务商密钥、目录、限额、用量和审计日志 | 整个实例都将丢失 |
| ClickHouse | 请求日志 | 日志历史丢失；用量、限额和预算不依赖它 |
| 主密钥 | 用于加密已保存服务商密钥的密钥 | 必须重新输入每个服务商密钥 |

Valkey 只保存计数器、缓存和短期数据，无需备份。网关会从 PostgreSQL 重建缺失的预算计数器，速率窗口则重新开始。

## 备份 PostgreSQL

在 Kaeso 运行时转储数据库：

```bash
docker compose exec -T postgres \
  pg_dump -U kaeso -Fc kaeso > kaeso-$(date +%F).dump
```

## 恢复 PostgreSQL

请把转储恢复到空数据库中，绝不要覆盖正在使用的数据库。`pg_restore --clean` 只替换转储中已有的内容。如果目标数据库已被较新版本迁移，就会同时留下两个版本的表，此后任何更新都无法再迁移它。

下面的命令把转储恢复到旧数据库旁边的一个新数据库中，等整个转储恢复完成后再交换两者。它们既适用于现有实例，也适用于新服务器：

```bash
docker compose stop gateway
docker compose exec -T postgres createdb -U postgres -O kaeso kaeso_restored &&
  docker compose exec -T postgres \
    pg_restore -U kaeso -d kaeso_restored --exit-on-error < kaeso-2026-10-15.dump &&
  docker compose exec -T postgres psql -U postgres -v ON_ERROR_STOP=1 \
    -c 'ALTER DATABASE kaeso RENAME TO kaeso_before' \
    -c 'ALTER DATABASE kaeso_restored RENAME TO kaeso' &&
  docker compose exec -T valkey valkey-cli flushall
```

最后一条命令会输出 `OK`。然后启动转储所属版本的网关，或更新版本的网关，后者会迁移恢复后的数据库。要回到较旧的版本，请让网关保持停止，并继续[降级](upgrades.md#降级)步骤。

```bash
docker compose start gateway
```

- **如果某条命令失败**，后面的命令不会运行，`kaeso` 仍是原来的数据库。排除原因后，用 `docker compose exec postgres dropdb -U postgres --if-exists kaeso_restored` 删除未完成的副本，再重新运行这些命令。
- **原来的数据库**会保留为 `kaeso_before`，因此磁盘需要容纳两者的空间。登录并成功调用一次模型后，用 `docker compose exec postgres dropdb -U postgres kaeso_before` 删除它。下一次恢复需要用到这个名称。
- **如果您以前用 `pg_restore --clean` 覆盖恢复过较新的数据库**，较旧的版本可以运行，但下一次更新会因 `relation "org_groups" already exists` 之类的错误而中止。用这些命令重新恢复同一个转储，实例就能再次更新。第一次恢复之后新增的内容会丢失。

在新服务器上恢复：

1. 把 `compose.yaml`、`.env`、`master-keys` 以及 `compose.override.yaml`（如果有）放回实例文件夹，并像[创建主密钥](installation.md#创建主密钥)中那样把 `master-keys` 交给网关的用户。
2. 用 `docker compose up -d --wait postgres valkey` 只启动所需的数据存储。
3. 用上面的命令恢复转储。
4. 用 `docker compose up -d --wait` 启动其余服务。

### 恢复会改变什么

- **PostgreSQL** 回到备份时的状态。此后的一切都会丢失：用量、审计日志，以及新增或更改的人员、项目、密钥和设置。此后删除的内容会重新出现，因此请再次撤销那些密钥、移除那些成员。通过登录而不是提供密钥来连接的服务商账号，可能需要重新连接。
- **Valkey** 从空白开始。网关会根据恢复的用量重建预算计数器，因此备份之后的支出不再计入。速率窗口重新开始，进行中的对话会在没有 Kaeso 所保存推理内容的情况下继续。如果不运行 `flushall`，备份之后的密钥和限额可能还会生效一段时间。
- **ClickHouse** 不在转储中，会保留其请求日志，包括备份之后的日志。只有回到较旧的版本时，才需要同时[重置 ClickHouse](#重置-clickhouse)。

### 您自己运行的 PostgreSQL

使用托管的 PostgreSQL 或您自己的服务器时，请先停止所有网关。如果可以在其中创建数据库，请创建一个归网关用户所有的空数据库，把转储恢复到其中，并让 `KAESO_POSTGRES_URL` 指向它：

```bash
pg_restore -d "$NEW_DATABASE_URL" --no-owner --exit-on-error < kaeso-2026-10-15.dump
```

如果不能创建，请清空现有的数据库。第一条命令会保留它的副本；万一出错，可以用同样的方式恢复：

```bash
pg_dump -Fc "$KAESO_POSTGRES_URL" > kaeso-before.dump &&
  psql "$KAESO_POSTGRES_URL" -v ON_ERROR_STOP=1 --single-transaction \
    -c 'SET client_min_messages TO warning' \
    -c 'DROP SCHEMA public CASCADE' -c 'CREATE SCHEMA public' &&
  pg_restore -d "$KAESO_POSTGRES_URL" --no-owner --exit-on-error < kaeso-2026-10-15.dump
```

该数据库中只能有 Kaeso 的内容，并且必须归该用户所有。然后清空 Valkey；如果其他应用也在使用它，则删除 [`KAESO_VALKEY_KEY_PREFIX`](configuration.md#数据库) 下的键。最后启动网关。

## 备份 ClickHouse

关闭请求日志的实例没有需要备份的 ClickHouse；使用您自己的 ClickHouse 的实例，把它与其他数据一起备份（[选择请求日志的保存方式](installation.md#选择请求日志的保存方式)）。

对于自带的 ClickHouse，使用 ClickHouse 的 `BACKUP` 命令备份到为备份配置的磁盘，或使用 `clickhouse-backup` 之类的工具。小型实例也可以停止 ClickHouse 并复制它的卷：

```bash
docker compose stop clickhouse
```

用常用的卷备份方式复制 `clickhouse` 卷，然后运行 `docker compose start clickhouse`。ClickHouse 停止期间，请求照常工作，其日志行在网关内存中等待，最多到 `KAESO_LOGS_BUFFER_SIZE`。

## 重置 ClickHouse

较旧的版本不会向已被较新版本迁移的 ClickHouse 数据库写入请求日志。请在网关停止时选择以下一种做法：

- **有升级前的副本**：停止 ClickHouse，把副本放回 `clickhouse` 卷并替换其全部内容，再启动 ClickHouse。副本之后的日志会丢失。
- **没有副本**：把较新的数据库放到一边，从空数据库开始，网关会在其中创建自己的表。控制台不再显示以前的请求日志；用量、限额和预算不依赖它们。

```bash
docker compose exec -T clickhouse clickhouse-client \
  -q 'RENAME DATABASE kaeso TO kaeso_before; CREATE DATABASE kaeso'
```

以前的日志保留在 `kaeso_before` 中并占用磁盘空间，直到您运行 `docker compose exec clickhouse clickhouse-client -q 'DROP DATABASE kaeso_before'`；下一次重置也需要用到这个名称。使用您自己的 ClickHouse 时，请改为创建一个空数据库，并在 `KAESO_CLICKHOUSE_DATABASE` 中填写它的名称。

## 妥善保管主密钥

主密钥就是 `compose.yaml` 旁边的 `master-keys` 文件。已保存的服务商密钥只记录加密它的主密钥的 ID，因此没有对应主密钥，数据库备份就无法解密服务商密钥。请把一份副本保存在密码管理器或机密存储中，不要放在数据库转储旁边。

## 轮换主密钥

`master-keys` 包含一个或多个以逗号分隔的密钥，当前使用的密钥排在最前：`k7c21e9d04a:…,k3f9a01bc2d:…`。Kaeso 用第一个密钥加密新机密，旧机密仍用各自的密钥解密。

1. 生成一个新密钥，写在旧密钥前面。命令直接写入现有文件，因此文件保留原有的所有者和权限。只有两个密钥都读取成功时才会写入，之后 shell 会清除这两个密钥：

```bash
new=$(docker compose exec -T gateway kaeso-instance master-key generate) &&
  old=$(sudo cat master-keys) &&
  printf '%s,%s\n' "$new" "$old" | sudo tee master-keys > /dev/null
unset new old
```

2. 重新创建网关，让它读取新文件：

```bash
docker compose up -d --wait --force-recreate gateway
```

3. 用新密钥重新加密每个已保存的机密：

```bash
docker compose exec gateway kaeso-instance master-key rewrap
```

该命令会报告每个密钥 ID 仍在加密多少个机密，以及哪些旧 ID 已不再被使用。

4. 从 `master-keys` 中删除不再使用的旧密钥，并用第 2 步的命令重新创建网关。有多个网关实例时，请等每个实例都使用新列表运行后再删除。轮换前发出的邮件中的退订链接由旧密钥签名，删除旧密钥后这些链接将失效，因此您可以为它们多保留旧密钥一段时间。

> [!WARNING]
> 只要已保存的机密使用了未配置的密钥 ID，网关就不会启动。在 `rewrap` 报告某个密钥未被使用之前，切勿删除它。

## 下一步

- [升级](upgrades.md)：更新到新版本，并留有可以回退的备份。
- [健康状态和指标](monitoring.md)：持续关注实例是否出现问题。

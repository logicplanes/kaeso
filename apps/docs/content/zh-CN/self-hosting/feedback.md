---
title: 来自控制台的反馈
description: “发送反馈”会发送什么、网关如何签名、update.kaeso.app 保留什么，以及如何关闭。
order: 20
---

每个登录控制台的人都可以向 Kaeso 的维护者反馈问题或想法：在您名字下方的账户菜单中选择**发送反馈**，在手机上则位于**设置**的末尾。控制台把消息交给您的网关，网关再转发给 `update.kaeso.app`。在此人按下**发送反馈**之前什么都不会发出，对话框会先向其显示确切的文本。

## 反馈包含什么

下面是一条完整的反馈，即网关转发的内容。对话框中的**发送哪些内容**会在发送前向此人显示这段文本。

```json
{
  "schema": 1,
  "kind": "problem",
  "message": "The request log stays empty after I added a key.",
  "reply_to": "owner@example.com",
  "details": {
    "version": "{{version}}",
    "deploy": "compose",
    "browser": "Firefox 140",
    "system": "macOS",
    "page": "/orgs/$org/projects/$project/logs"
  }
}
```

| 字段 | 取值 | 含义 |
| --- | --- | --- |
| `schema` | `1` | 格式。 |
| `kind` | `problem`、`idea`、`other` | 此人的选择：**问题**、**想法**或**其他**。 |
| `message` | 1 到 2,000 个字符 | 此人写的内容。 |
| `reply_to` | 电子邮件地址或 `null` | 仅当勾选 **Kaeso 可以通过电子邮件回复我**时：账户的地址，可以修改。 |
| `details` | 下面五个值或 `null` | 仅当勾选**附加技术详情**时。 |
| `details.version` | 例如 `{{version}}` | 网关运行的 Kaeso 版本。 |
| `details.deploy` | `compose`, `helm`, `kubernetes`, `cloud-run`, `ecs`, `fly`, `render`, `railway`, `azure-container-apps`, `other` | Kaeso 的运行方式。 |
| `details.browser` | 例如 `Firefox 140`，或 `null` | 浏览器及其主版本号。 |
| `details.system` | `iPadOS`、`iOS`、`Android`、`ChromeOS`、`Windows`、`macOS`、`Linux`，或 `null` | 操作系统。 |
| `details.page` | 例如 `/orgs/$org/projects/$project/logs` | 以路由表示的控制台页面：`$org` 和 `$project` 代替原来的 ID，不含查询参数。 |

网关在发送前检查每个字段：`version` 和 `deploy` 必须是它自己的，`page` 必须是不含 ID 的路由。

## 反馈从不包含什么

- 日志、密钥、提示词、回答或请求的任何其他内容
- 组织、项目、用户或密钥的名称或 ID，以及账户的名称
- 您的域名、公共 URL、主机名或 IP 地址
- 使用报告中的任何内容，以及任何能将反馈与之关联的信息

消息里写什么由写的人决定；对话框询问的是发生了什么，而不是数据。

## 如何传送

浏览器从不与 `update.kaeso.app` 通信。它把反馈发送到网关的 Platform API，由网关转发，因此每条反馈都来自一个网关。

```mermaid
sequenceDiagram
    accTitle: 一条反馈如何传送
    accDescr: 控制台把反馈发送给网关。网关首次注册自己的密钥，获取一道题目，解出后把签名的反馈发送到 update.kaeso.app，后者返回一个编号。
    participant C as 控制台
    participant G as 网关
    participant U as update.kaeso.app
    C->>G: POST /platform/v1/me/feedback
    G->>U: 注册实例的密钥（仅首次）
    G->>U: 请求一道题目
    U-->>G: 题目
    G->>G: 工作量证明，约一秒
    G->>U: 带证明的签名反馈
    U-->>G: 编号
    G-->>C: 已发送
```

- **实例的密钥。** 首次发送反馈时，网关生成一对 Ed25519 密钥。私钥保存在数据库中，与服务商密钥一样用[主密钥](configuration.md#主密钥)加密；`update.kaeso.app` 只保存公钥。它仅凭这个密钥识别实例：网关只注册这个密钥，其他任何内容都不引用它。
- **签名。** 每个请求都带有 HTTP 消息签名（[RFC 9421](https://www.rfc-editor.org/rfc/rfc9421)），覆盖方法、路径和正文摘要（[RFC 9530](https://www.rfc-editor.org/rfc/rfc9530)），并带有时间和随机 nonce。`update.kaeso.app` 拒绝错误的签名、相差超过五分钟的时间以及已经见过的 nonce。
- **工作量证明。** 每条反馈之前，`update.kaeso.app` 会发出一道题目，网关需要约一秒的单核时间和 8 MiB 内存（Argon2id），且与这段正文绑定。网关在处理请求的线程之外逐条计算。

Kaeso 是开源的，因此没人能证明一个请求来自未经修改的网关。这些措施转而让滥用变得缓慢且可追溯：密钥可以被封禁，每个密钥每天只能发送少量消息，每天的新密钥数量有限，而且每条消息都要花一秒的计算。它们无法阻止有人写无意义的内容；愿意连续多天运行许多实例的人仍可能发送超出应有数量的消息，届时维护者会暂时关闭这个渠道。

## 限制

- 网关上：每人每小时 5 条，每个实例每天 30 条。被拒绝时会说明需要等待多久。
- `update.kaeso.app` 上：注册至少一天的密钥每天 10 条，更新的密钥每天 2 条；所有实例合计有一个上限；每个地址每天只能注册少量新密钥，仅在内存中计数。

## 关闭反馈

以下任一方式都会为所有人隐藏**发送反馈**：

- **在控制台中：** 实例管理员在**设置** › **实例** › **更新** › **来自控制台的反馈**中关闭**允许发送反馈**。实例审计日志会记录此更改。
- **在配置中：** 在 `.env` 中设置 `KAESO_FEEDBACK=off`，或在 TOML 文件中设置 `feedback = false`（[配置](configuration.md#更新)），然后重启网关。它优先于控制台中的设置。
- **关闭版本检查时：** 设置 `KAESO_UPDATES_CHECK=false` 后，网关不与任何版本服务器通信，因此反馈也会关闭。
- **使用镜像时：** 当 `KAESO_UPDATES_RELEASES_URL` 指向您自己的镜像时，反馈会改为发送到该镜像的 `/v1/feedback`。指向 GitHub 的 API 时，反馈处于关闭状态。

```bash
echo "KAESO_FEEDBACK=off" >> .env
docker compose up -d --wait
```

关闭[使用报告](usage-report.md)不会关闭反馈：每条反馈都由用户主动发送。如果网关在上次检查时无法连接版本服务器，对话框仍会打开，并说明为什么无法发送。演示实例从不提供此功能。

## 您的实例记录什么

实例审计日志记录**已向 Kaeso 的开发者发送反馈**，包括发送者、反馈类型，以及是否附加了回复地址和详情；从不记录消息本身。**设置** › **实例** › **更新** › **来自控制台的反馈**显示密钥的指纹以及上次发送反馈的时间。

## update.kaeso.app 保留什么

| 内容 | 保留多久 |
| --- | --- |
| 每条反馈：上面的字段、到达时间、密钥指纹，以及密钥当时是否为新密钥 | 到达后 180 天 |
| 每个密钥：公钥、注册时间和最后使用时间 | 最后一次使用后 365 天 |
| 用于按地址限制的地址 | 仅在内存中，从不保存 |

维护者私下阅读反馈，回复地址只用于回复该条反馈。任何内容都不会被共享、公开或与使用报告关联。与每个请求一样，它会连同地址在服务器的访问日志中保留 14 天。Kaeso 的[隐私政策](https://kaeso.app/zh-CN/datenschutz#feedback)是具有约束力的说明。

## 下一步

- [Kaeso 回传的数据](usage-report.md)：查看与反馈相互独立的每日使用报告。
- [实例管理](../console/instance-administration.md#更新-kaeso)：在控制台中关闭反馈。
- [配置](configuration.md#更新)：在 `.env` 或 TOML 文件中设置反馈、报告和版本检查。

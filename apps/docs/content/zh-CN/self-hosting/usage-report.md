---
title: Kaeso 回传的数据
description: 匿名的每日使用报告：逐个字段说明、发送时间、保留哪些数据以及如何关闭。
order: 8
---

网关每天向 `update.kaeso.app` 发送一份简短的匿名报告：运行的是哪个版本、以何种方式运行，以及大致的使用量。Kaeso 的维护者借此了解哪些版本仍在使用，从而知道旧版本还需要修复多久。报告从不包含名称、地址或内容，您也可以将其关闭。

## 报告包含什么

下面是一份完整的报告。控制台在“**实例** › **更新** › **匿名使用报告**”中显示您的实例下次发送的报告。

```json
{
  "schema": 1,
  "install_id": "5f0c9a1e5b7d4c2a8e6f1b0d9c7a5e3f",
  "version": "{{version}}",
  "channel": "stable",
  "deploy": "compose",
  "arch": "x86_64",
  "replicas": "1",
  "requests": "1000-9999"
}
```

| 字段 | 取值 | 含义 |
| --- | --- | --- |
| `schema` | `1` | 报告的格式。新增字段意味着新的编号，并会再次提醒实例管理员。 |
| `install_id` | 32 个十六进制字符 | 128 位随机数，只生成一次并保存在实例的数据库中。它不与实例中的任何其他信息关联，实例管理员可以随时更换。 |
| `version` | 例如 `{{version}}` | 网关运行的 Kaeso 版本。 |
| `channel` | `stable`、`prerelease` | 向实例提供的版本（[更新器会安装哪些版本](upgrades.md#更新器会安装哪些版本)）。 |
| `deploy` | `compose`、`helm`、`kubernetes`、`cloud-run`、`ecs`、`fly`、`render`、`railway`、`azure-container-apps`、`other` | Kaeso 的运行方式：使用 Helm chart 时为 `helm`；平台则根据它在每个容器中设置的变量识别；设置了更新器（如安装程序所做）时为 `compose`；其他情况为 `other`。 |
| `arch` | `x86_64`、`aarch64`、`other` | 网关的 CPU 架构。 |
| `replicas` | `1`、`2-3`、`4-9`、`10+` | 最近 15 分钟内运行的网关数量，以范围表示（[多个网关](scaling.md)）。 |
| `requests` | `0`、`1-99`、`100-999`、`1000-9999`、`10000-99999`、`100000-999999`、`1000000-9999999`、`10000000+` | 网关在前一天（UTC）处理的模型请求，所有组织合计，以范围表示。仅由[外部来源](../sources/index.md)上报的请求不计入。 |

对于 `deploy`，网关只读取以下变量是否已设置，从不读取其值：`K_SERVICE`（Cloud Run）、以 `AWS_ECS_` 开头的 `AWS_EXECUTION_ENV`（Amazon ECS）、`FLY_APP_NAME`（Fly.io）、值为 `true` 的 `RENDER`（Render）、`RAILWAY_SERVICE_ID`（Railway）、`CONTAINER_APP_NAME`（Azure Container Apps）以及 `KUBERNETES_SERVICE_HOST`（其他 Kubernetes）。

## 报告从不包含什么

- 您的域名、公开 URL、主机名或 IP 地址
- 组织、项目、用户、密钥或服务商的名称或 ID
- 模型、提示词、回答、工具调用或任何其他内容
- 请求、Token 或费用的确切数量
- 实例的时区、设置，或任何关于使用者的信息

请求带有网关的 `User-Agent`（`kaeso-gateway/<version>`），除此之外没有值得一提的内容：没有 Cookie，也没有密钥。和所有连接一样，它来自您服务器的 IP 地址。`update.kaeso.app` 不会将地址与报告一起保存。

## 何时发送

- 每 24 小时一次，外加最多一小时的随机延迟，在一次成功连到服务器的定时版本检查之后立即通过同一连接发送。从不在回答请求的过程中发送。
- 实例首次运行会发送报告的版本（升级或新安装）后，第一份报告会等待一周，让您有时间阅读提示并先将其关闭。若实例管理员在控制台回应提示并选择保持开启，则会立即开始。
- 每天只尝试一次。发送失败的报告要到第二天才会再次发送；若服务器要求等待更久，网关最多等待一周。
- 运行[多个网关](scaling.md)时，由其中一个发送。

报告开启时，网关在启动时记录一行日志，每次发送报告时也记录一行。

## 关闭报告

以下任一方式都会停止报告：

- **在控制台中：** 实例管理员在“**实例** › **更新** › **匿名使用报告**”中关闭“**发送使用报告**”。实例审计日志会记录这一更改。
- **在配置中：** 在 `.env` 中设置 `KAESO_USAGE_REPORT=off`，或在 TOML 文件中设置 `usage_report = false`（[配置](configuration.md#更新)），然后重启网关。它优先于控制台中的设置。
- **关闭版本检查：** `KAESO_UPDATES_CHECK=false` 既不发送检查，也不发送报告（[无法联网的实例](upgrades.md#无法联网的实例)）。
- **使用镜像：** 当 `KAESO_UPDATES_RELEASES_URL` 指向您自己的镜像时，报告会发送到该镜像的 `/v1/reports`，不会到达 `update.kaeso.app`。若指向 GitHub 的 API，则不发送报告。

```bash
echo "KAESO_USAGE_REPORT=off" >> .env
docker compose up -d --wait
```

在 Kubernetes 上，请在 chart 的 values 中设置 `gateway.env.KAESO_USAGE_REPORT=off`。在托管平台上，请将该变量添加到网关的服务中。

同一位置的“**新的实例 ID**”会更换 ID。之后的报告无法与之前的报告关联。

## update.kaeso.app 保留什么

`update.kaeso.app` 背后的服务会按上述字段检查每份报告，拒绝其他任何内容。它从不为报告读取客户端的 IP 地址。

| 内容 | 保留时长 |
| --- | --- |
| 每个实例：`install_id` 的带密钥哈希、首次和最后一次报告的日期，以及最后一份报告的字段 | 最后一份报告后 90 天 |
| 每天：报告的实例数量，按版本和请求范围，以及按渠道、`deploy`、`arch` 和 `replicas` 统计的计数 | 730 天 |

维护者仅在内部查看这些数字。它们不会被共享或公开，也不会与其他数据合并。和所有请求一样，报告及其地址会在服务器的访问日志中保留 14 天。Kaeso 的[隐私政策](https://kaeso.app/zh-CN/datenschutz#nutzungsbericht)是具有约束力的说明。

## 为什么用范围而不是确切数字

精确到每个请求的每日数量足以逐日追踪一个实例，即使更换了实例 ID 也是如此；而实例的使用量只与其运营者相关。范围既能回答维护者的问题——某个版本是否仍有真实流量——又避免了这两点。

## 下一步

- [来自控制台的反馈](feedback.md)：查看用户按下“发送反馈”时会发送什么。
- [升级](upgrades.md)：更新 Kaeso，并选择向实例提供哪些版本。
- [配置](configuration.md#更新)：在 `.env` 或 TOML 文件中设置报告和版本检查。
- [要求](requirements.md#网络)：查看实例建立的每个连接。

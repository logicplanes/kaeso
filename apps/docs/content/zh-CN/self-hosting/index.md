---
title: 运维
description: 在自己的服务器上部署 Kaeso，并对其进行配置、升级、备份、监控和扩展。
order: 6
---

Kaeso 以一个 Docker Compose 项目的形式运行在您的服务器上。[快速开始](../get-started/quick-start.md)负责安装，之后的一切都在这些页面中，从规划服务器到运行多个网关。

## 下一步

- [系统要求](requirements.md)：确定服务器规格、开放网络，并为请求日志规划磁盘。
- [实例的工作原理](how-it-works.md)：了解运行哪些服务、各自保存什么，以及它们如何相互隔离。
- [安装](installation.md)：了解安装脚本做了什么，安装指定版本，在自己的电脑上试用 Kaeso，并运行它的命令。
- [托管平台](platforms/index.md)：用仓库中的模板在 Render、Railway、DigitalOcean、Fly.io、AWS、Azure、Google Cloud、Coolify、Dokploy 或 CapRover 上运行 Kaeso。
- [域名和 TLS](domains-and-tls.md)：在自己的域名下提供 Kaeso，或放在已有的代理后面。
- [配置](configuration.md)：查找每项设置及其所在位置。
- [电子邮件](email.md)：连接 SMTP 服务器，并了解 Kaeso 发送哪些邮件。
- [登录和单点登录](sign-in.md)：选择登录方式，并在所有方式都失效时重新登录。
- [单点登录账户](single-sign-on-accounts.md)：了解谁可以通过组织的身份提供商登录，以及组织管理哪些账户。
- [SAML 单点登录](sign-in-saml.md)：通过 SAML 2.0 连接身份提供商，附 Okta、Entra ID 和 Google Workspace 的设置步骤。
- [升级](upgrades.md)：选择新版本是自行安装还是等您决定，并在某个版本等待您处理时手动更新。
- [备份和主密钥](backups.md)：备份数据库和主密钥，并轮换主密钥。
- [保护您的实例](security.md)：逐项保护主密钥、登录、网络和请求内容。
- [健康状态和指标](monitoring.md)：检查健康状态、抓取 Prometheus 指标并阅读日志。
- [故障排除](troubleshooting.md)：为遇到的问题找到解决方法。
- [多个网关](scaling.md)：在 Caddy 或负载均衡器后面运行多个网关，并了解它们共享什么。
- [性能](performance.md)：了解在 BerriAI 的基准测试中，Kaeso 与其他网关相比增加了多少时间、CPU 和内存。
- [后量子密码学](post-quantum.md)：了解是什么在保护实例免受量子计算机的威胁，以及如何检查。
- [Kaeso 回传的数据](usage-report.md)：逐个字段查看匿名的每日使用报告、实例如何同意发送，以及如何关闭。
- [来自控制台的反馈](feedback.md)：查看“发送反馈”会发送什么、网关如何签名，并将其关闭。
- [来自 Kaeso 的公告](announcements.md)：查看 Kaeso 的维护者在控制台中展示什么、网关如何核实，并将其关闭。

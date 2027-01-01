---
title: 开发
description: 构建、测试和修改 Kaeso，从全新克隆到合并拉取请求。
order: 8
---

这些页面面向修改 Kaeso 本身的人。所有内容都在同一个仓库 [logicplanes/kaeso](https://github.com/logicplanes/kaeso) 中，并以同一个版本一起发布。

| 路径 | 内容 | 构建方式 |
| --- | --- | --- |
| `crates/` | 网关、更新器、KPP（`kaeso-kpp`、`kaeso-codecs`）、SDK 一致性服务器和仓库任务（`xtask`） | Rust、Cargo |
| `apps/console` | Web 控制台 | TypeScript、React |
| `apps/docs` | 本文档 | Markdown、TypeScript |
| `apps/workbench` | Kaeso 自有组件的每种状态，用于开发和测试；从不发布 | Astro、React |
| `apps/desktop` | Mac 版 Kaeso 应用，在原生窗口中显示控制台 | Swift、AppKit、SwiftUI |
| `apps/desktop-windows-linux` | Windows 和 Linux 版 Kaeso 应用，在原生窗口中显示控制台 | Rust、Tauri、React |
| `apps/mcp-views` | Kaeso 的 MCP 服务器在支持 MCP Apps 的客户端中显示的交互视图，内置于网关 | TypeScript、React |
| `packages/ui`、`packages/tokens` | Kaeso 的组件库和设计令牌，基于 Logicplanes 的通用组件库 [Taso](https://taso-ui.com) 构建 | TypeScript、React |
| `e2e/` | 用官方 Python SDK 测试 KPP、网关、其 MCP 门户、全新实例和 Helm chart | Python |
| `fuzz/` | 每个 KPP 解码器的模糊测试目标 | Rust |
| `deploy/` | Dockerfile、自托管用的 `compose.yaml`、Helm chart、各平台模板和开发栈 | Docker、Helm |
| `plugins/` | 用于 Kaeso MCP 服务器的 Claude Code 和 Grok Build（原 Cursor）插件 | JSON、Markdown |
| `openapi.json` | Platform API 文档，由网关代码生成 | |

Cargo 构建 Rust 工作区，pnpm 构建 TypeScript 工作区，两者都在仓库根目录运行。

## 下一步

- [本地环境搭建](local-setup.md)：从全新克隆到带示例数据的控制台，并让测试全部通过。
- [参与贡献](contributing.md)：报告问题、提出变更，并让拉取请求顺利合并。
- [开发栈](stack.md)：更改端口、运行第二个栈，或从源码运行网关。
- [测试](testing.md)：运行变更必须通过的检查，并找到覆盖代码的测试套件。
- [网关基准测试](benchmark.md)：测量 Kaeso 增加的时间和内存，从单个请求到数千个流。
- [翻译](translations.md)：用英语、德语和简体中文写出每一个词。
- [编写文档](documentation.md)：编写和翻译本站的页面。
- [架构](architecture/index.md)：了解网关、控制台、文档和更新器的构建方式。
- [KPP 内部实现](kpp/index.md)：修改在各 API 格式之间转换的编解码器。
- [发布](releasing.md)：确定版本号，发布并部署新版本。

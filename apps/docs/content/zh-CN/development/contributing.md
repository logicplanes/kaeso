---
title: 参与贡献
description: 报告问题、提出变更，并让拉取请求顺利合并。
order: 2
---

在 [Discussions](https://github.com/logicplanes/kaeso/discussions) 中提问和分享想法，把缺陷和具体的功能请求提交为 [issue](https://github.com/logicplanes/kaeso/issues)。比小修复更大的改动，先开一个 issue，在写代码之前与维护者就方案达成一致。所有参与者都遵守[行为准则](https://github.com/logicplanes/kaeso/blob/dev/CODE_OF_CONDUCT.md)。

## 发起讨论

在做出任何决定之前，先在 Discussions 中讨论想法。**Ideas** 用于希望拥有的功能，**Q&A** 用于安装、运行或使用 Kaeso 的问题，**Show and tell** 用于展示自己的作品。维护者认可的想法会成为功能请求。

## 提交 issue

选择合适的模板：

| 模板 | 用于 |
| --- | --- |
| Bug report | Kaeso 做了不该做的事，或没有做该做的事。模板会询问版本、所属领域、发生了什么、最小复现以及 Kaeso 的运行方式。对于界面上看到的问题，还会询问语言、主题、宽度和浏览器 |
| Feature request | 新功能、对现有功能的修改，或文档应当说明的内容。涉及线路字段时，附上服务商的文档或 OpenAPI 模式链接 |

粘贴任何内容之前，先删除其中的 API 密钥、服务商密钥、会话 Cookie 和个人数据。

> [!IMPORTANT]
> 通过仓库的[安全公告](https://github.com/logicplanes/kaeso/security/advisories/new)私下报告安全问题，绝不要提交公开 issue。[`SECURITY.md`](https://github.com/logicplanes/kaeso/blob/dev/SECURITY.md) 说明了报告应包含的内容以及后续流程。

## 进行变更

1. 从默认分支 `dev` 创建分支。
2. 先写一个失败的测试。修复缺陷时，先用测试重现这个缺陷。
3. 修改代码，直到测试通过。
4. 在同一个拉取请求中修改变更涉及的其他所有内容。Platform API 的变更要同时更新网关、控制台和 `openapi.json`。KPP 的变更从一个 [fixture](kpp/fixtures.md) 开始，并更新该方言的映射页面。
5. 当使用、运行或集成 Kaeso 的人会注意到这个变更时，用英语、德语和简体中文更新文档（[编写文档](documentation.md)）。
6. 运行[完成变更之前](testing.md#完成变更之前)列出的检查。为每一个改动过的界面拍摄[前后对比截图](testing.md#前后对比截图)，并逐张查看。
7. 向 `dev` 提交一个只包含这一项变更的拉取请求。模板会询问用户会注意到什么、谁能访问改动的内容以及在哪里检查、如何测试，并要求附上截图和检查清单。

修改 Platform API 之后，重新生成 `openapi.json`，并与变更一起提交：

```bash
cargo run -q -p kaeso-instance -- openapi > openapi.json
```

修改权限、角色或设置会改变某个[参考快照](testing.md#快照与参考文档)。审阅其差异，并更新它对应的页面。

## 撰写标题

标题会成为这个拉取请求在变更日志中的那一行，所以要写成一句话，说明对使用、运行 Kaeso 或基于它构建的人有什么变化。例如：“Keep dialogs centered and resize them smoothly when their content changes”。不要修改 `CHANGELOG.md`：Release 工作流会根据已合并的拉取请求生成它。

**Labels** 工作流会根据改动的文件设置领域标签（例如 `area: console`）和 `internal`。当标题的第一个词选不中正确的分节时，维护者会设置类型标签，例如 `fixed`（[标签](releasing.md#标签)）。

## 合并

必需的 **CI** 检查通过后，拉取请求即可合并（[持续集成](testing.md#持续集成)）。它会作为一个压缩后的提交合并，提交主题就是标题，所以每条提交信息都要说明改了什么、为什么改。

提交贡献即表示同意以 [MIT 许可证](https://github.com/logicplanes/kaeso/blob/dev/LICENSE)授权这些贡献。

## 堆叠相互依赖的拉取请求

当一项变更依赖另一项尚未合并的变更时，把它们作为一个堆栈提交，而不是合成一个大的拉取请求。先安装一次 `gh stack` 命令：

```bash
gh extension install github/gh-stack
```

在 `dev` 上开始一个堆栈，为每项变更在下方分支之上添加一个分支，然后提交拉取请求：

```bash
gh stack init
gh stack add store-tokens
gh stack submit
```

`gh stack submit` 会推送每个分支，并为每个分支创建一个以下方分支为基础的拉取请求。下方的分支变化后，`gh stack rebase` 会更新其余分支。拉取请求从底部开始依次审阅和合并，每个都要有自己的绿色 CI。

## 遵守仓库规则

每项变更都遵守以下规则，其中大多数由 CI 检查：

- **只在代码无法说明原因时写注释。** 名称、类型、小函数和测试说明代码做什么，本文档说明如何使用。注释只写细心的读者否则会忽略的原因。它说明针对别处缺陷的变通做法（附上链接）、类型无法保证的安全约束，或某个限制或顺序的来源。注释从不描述下一行代码在做什么；不要提交被注释掉的代码或 `TODO` 备注，请改为创建 issue。文档注释只用于已发布的 crate 和包的公共 API。这些页面的代码块中从不包含注释。**Repository checks** 任务会拒绝 `TODO`、`FIXME`、`XXX` 和 `HACK` 备注，其余由评审决定。
- **测试断言的是人或应用看到的内容。** 测试是确定性的：注入时钟，不使用 sleep。覆盖率阈值只升不降。
- **界面只使用 `@logicplanes/kaeso-ui`**，`className` 只用于布局，每个词都有三种语言（[翻译](translations.md)）。
- **JavaScript 只用 pnpm**，一次性工具用 `pnpm dlx`。Cargo 构建 Rust 代码，锁文件只通过各自的工具修改。CI 按锁文件原样安装和构建（`--frozen-lockfile`、`--locked`、`--require-hashes`，由 `scripts/locked-builds.test.mjs` 检查），因此依赖变更要在同一个拉取请求中附带其锁文件。
- **仓库中不放机密信息或个人数据。** Kaeso 本身写作 `kaeso.example.com`，密钥写作 `sk-kso-…`，读者或所有者写作 `owner@example.com`。其他一切，例如身份提供商或 SMTP 服务器，使用保留域名 `example.com` 或 `.example` 下的其他名称（[RFC 2606](https://www.rfc-editor.org/rfc/rfc2606)），绝不使用真实的主机、密钥或人员。
- **拉取请求、议题、评论和提交信息中不写您自己的实例或账号的细节：** 不写测试变更所用的主机、地址或路径，不写服务商账号的密钥、套餐、余额或配额，也不写用量数字。写“一个线上实例”或“一台测试服务器”，描述服务商的行为，而不是您的账号拥有什么。
- **仓库中不放计划。** 路线图、待办事项和未决问题都放到 issue 中。

网关有自己的附加规则，例如不允许 panic、金额不使用浮点数（[网关规则](architecture/gateway.md#规则)）。KPP 也是如此（[设计原则](kpp/index.md#设计原则)）。

仓库根目录以及 `crates`、`packages`、`apps/console`、`apps/docs`、`apps/workbench`、`apps/desktop` 和 `apps/desktop-windows-linux` 各有一个 `AGENTS.md`，概括该部分的规则和检查，供编码代理和人阅读。`packages/ui/AGENTS.md` 收录用 UI 库构建界面的应用须遵守的规则，并随该库的 npm 包一起发布。

## 添加依赖

用 `pnpm --filter <package> add --save-exact <name>` 以精确版本添加 JavaScript 依赖，用 `cargo add` 添加 Rust 依赖。在拉取请求的描述中用一行说明为什么需要它。

Kaeso 采用 MIT 许可证，它发布的所有内容都只依赖宽松许可证的代码。GPL、LGPL 和 AGPL 代码一律不允许，唯一的例外是 [Windows 和 Linux 版应用](#windows-和-linux-版应用)。两项检查负责执行这一政策：

| 发布的内容 | 允许的许可证 | 检查方式 |
| --- | --- | --- |
| 网关和更新器 | `deny.toml` 中的列表：MIT、MIT-0、Apache-2.0、Apache-2.0 WITH LLVM-exception、BSD-2-Clause、BSD-3-Clause、ISC、Unicode 和 Zlib | `cargo deny check` |
| `kaeso-kpp`、`kaeso-codecs` | 同一列表，没有例外 | `cargo deny --manifest-path crates/kaeso-codecs/Cargo.toml check` |
| UI 库、控制台和文档 | MIT、ISC、BSD-2-Clause、BSD-3-Clause、Apache-2.0 和 0BSD | `pnpm build` 之后运行 `pnpm licenses:check` |
| Windows 和 Linux 版应用 | 同一列表，另有五个指名的 crate 可用 MPL-2.0 | `cargo deny --manifest-path apps/desktop-windows-linux/src-tauri/Cargo.toml check` |

`cargo deny check` 还会拒绝有安全公告的 crate、已撤回的 crate、通配符版本，以及来自未知注册表或 Git 仓库的 crate。少数只通过其他 crate 间接进入网关的 crate 对另一种宽松许可证有例外。`deny.toml` 逐一列出了它们。不会影响 Kaeso 且没有修复版本的安全公告，会连同原因同时在 `deny.toml` 和 OpenSSF Scorecard 读取的 `osv-scanner.toml` 中忽略；两份列表不一致时 `pnpm test` 会失败。

只在测试或构建中运行的工具（例如 axe-core）永远不会进入软件包、镜像或发布的网站。UI 库的字体 Inter 和 Geist Mono 采用 SIL Open Font License，缺少其许可证文件的软件包会被 `pnpm release:check` 拒绝。

每个发布文件都在 `THIRD-PARTY-NOTICES.txt` 中附带构建它所用的 crate 和 npm 包的许可证；`NOTICE.md` 说明了每个文件的位置。未发布许可证文件的依赖会从 `crates/kaeso-notices/texts` 获取其许可证的标准文本。如果该文件夹中没有该许可证的文本，crate 会使 `cargo test -p kaeso-notices` 失败，npm 包会使控制台镜像的构建失败；请在该文件夹中添加文本。

### Windows 和 Linux 版应用

[Windows 和 Linux 版应用](../console/desktop-app-windows-linux.md)用 Tauri 构建，Tauri 给上述规则带来两处例外。应用自己的代码仍采用 MIT 许可证。

- **五个 MPL-2.0 的 crate。** `cssparser`、`cssparser-macros`、`selectors` 和 `dtoa-short` 随 Tauri 而来，`option-ext` 随查找用户文件夹的 crate 而来。MPL-2.0 是以单个文件为范围的 copyleft。应用原样使用这五个 crate，`apps/desktop-windows-linux/src-tauri/deny.toml` 逐一列出了它们。
- **AppImage 中的 LGPL 库。** 在 Linux 上，应用用 GTK 绘制窗口，用 WebKitGTK 绘制页面，两者都采用 LGPL。deb 和 rpm 软件包使用发行版自带的副本。AppImage 则原样携带这两个库及其依赖的库，并保持为独立文件，任何人都可以替换。

Windows 安装程序不携带这些库：它使用 Windows 自带的 Microsoft Edge WebView2。其他 crate 和软件包都不得使用这些例外。

KPP 的库代码只能依赖 `serde`、`serde_json`、`bytes`、`thiserror`、`indexmap`、`base64` 和 `mime`，其政策禁止 `tokio`、`reqwest`、`hyper` 和 `axum`。其他任何依赖都要先征得维护者同意。

## 下一步

- [本地环境搭建](local-setup.md)：让本地检出带着示例数据运行起来。
- [测试](testing.md)：找到覆盖本次变更的测试套件。
- [编写文档](documentation.md)：更新变更涉及的页面。
- [翻译](translations.md)：为新文本补充德语和中文。

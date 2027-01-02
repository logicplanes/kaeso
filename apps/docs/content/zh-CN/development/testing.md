---
title: 测试
description: 变更必须通过的每一项检查、每个测试套件覆盖的内容，以及运行方式。
order: 4
---

每项变更都带有测试，断言人或应用看到的内容。命令都在仓库根目录运行。需要数据库的测试套件依赖[开发栈](stack.md)。

## 完成变更之前

每项变更都要通过这些命令：

```bash
pnpm lint
pnpm format:check
pnpm typecheck
pnpm test
pnpm i18n
pnpm knip
pnpm build
pnpm licenses:check
pnpm release:check
pnpm e2e
```

```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo coverage-kpp
cargo coverage-gateway
cargo test -p xtask -p kpp-conformance
cargo deny check
cargo deny --manifest-path crates/kaeso-codecs/Cargo.toml check
cargo sqlx prepare --workspace --check
cargo run -q -p kaeso-instance -- openapi | diff - openapi.json
```

然后针对改动的部分运行：

| 改动 | 还要运行 |
| --- | --- |
| KPP | [SDK 一致性](#sdk-一致性)套件、`cargo test --doc -p kaeso-kpp -p kaeso-codecs` 以及[模糊测试目标的检查](#模糊测试) |
| 网关 | [SDK 测试套件](#sdk-测试套件) |
| `deploy/`、Dockerfile、打包 | [安装测试](#安装测试)和 `docker build -f deploy/console.Dockerfile .` |
| `.github/workflows` | `actionlint`, `zizmor .github/workflows` |
| `apps/desktop` | [Mac 版应用的测试](#mac-版应用) |
| `apps/desktop-windows-linux` | [Windows 和 Linux 版应用的测试](#windows-和-linux-版应用) |
| 界面 | [前后对比截图](#前后对比截图) |

[持续集成](#持续集成)会对每个拉取请求运行同样的检查。

### 前后对比截图

改变用户所见内容的拉取请求要用前后对比截图来展示。截图涵盖浅色和深色主题、手机和桌面宽度、英语，文字有变化时还有德语和中文，并且使用 WebKit。对于控制台，`pnpm shots` 会从[带示例数据的开发栈](stack.md)一次拍完。它构建两次控制台：一次基于您的分支从 `origin/dev` 分出的提交，一次基于您当前的检出。然后用相同的数据显示两者，并把截图表格写入 `apps/console/.shots/out/pictures.md`：

```bash
pnpm shots /orgs/{org}/projects/{project}/keys --languages en,de,zh-CN
```

`{org}` 和 `{project}` 代表示例数据中的组织和项目。`--plan` 接受一个模块，其中列出页面以及在每个页面上执行的步骤，例如打开对话框；`pnpm shots --help` 列出所有选项。推送之前，以原始尺寸查看每张截图，并修正看起来不对的地方。

## TypeScript

| 命令 | 检查内容 |
| --- | --- |
| `pnpm lint` | 每个包中的 ESLint 或 oxlint，带有 Kaeso 自己的规则：类名只用于布局，令牌之外不出现颜色，控制台中不直接写文本。对文档，用 `check:content` 检查每个页面 |
| `pnpm format:check` | Prettier |
| `pnpm typecheck` | 构建 `packages/` 中的库之后运行 TypeScript |
| `pnpm test` | 两个库、控制台和文档中带覆盖率阈值的 Vitest。然后运行 `scripts/` 的测试，其中包括[版本检查](releasing.md#仓库中的版本号) |
| `pnpm i18n` | 控制台的每条文本都有占位符相同的德语和中文，且没有多余的条目（[翻译](translations.md#检查)） |
| `pnpm knip` | 未使用的文件、导出和依赖 |
| `pnpm build` | 每个生产构建及其打包预算。随后文档的构建会运行 `scripts/check-site.mjs`，检查站点地图和每个页面的头部 |
| `pnpm licenses:check` | 构建之后：每个代码随产品发布的包的许可证（[许可证政策](contributing.md#添加依赖)） |
| `pnpm release:check` | 构建之后：两个库按 npm 的方式打包，包含必须发布的每个文件，且版本一致 |
| `pnpm e2e` | 依次运行控制台、文档和工作台中的 Playwright。工作台的套件测试其构建产物，所以先运行 `pnpm build` |

`pnpm --filter <package> <script>` 运行某个包的脚本。这些包是 `kaeso-console`、`kaeso-docs`、`kaeso-workbench`、`@logicplanes/kaeso-ui` 和 `@logicplanes/kaeso-tokens`。修改某个库之后，在按包过滤运行之前先运行 `pnpm build:packages`。每个包的覆盖率阈值在其 `vitest.config.ts` 中，只升不降。

Playwright 需要 Chromium，工作台的测试套件和控制台的导航 spec 还需要 WebKit，只需安装一次：

```bash
pnpm --filter kaeso-console exec playwright install chromium webkit
pnpm --filter kaeso-workbench exec playwright install webkit
```

### 控制台

单元测试在 happy-dom 中运行，Platform API 按测试打桩（`apps/console/src/test/network.ts`，fixture 在 `src/test/fixtures/`）。`renderApp(path)` 在某个地址挂载整个控制台，`renderUi` 挂载单个组件。

测试断言人看到的内容和发出的请求，并且以任意顺序都能通过。要检查顺序，运行 `pnpm --filter kaeso-console exec vitest run --sequence.shuffle`。`src/routes` 下的测试文件以 `-` 开头，路由生成器会跳过它们。

端到端套件从不触碰开发栈。它启动自己的 Compose 项目 `kaeso-console-e2e`，网关在 `127.0.0.1:28080`，控制台在 http://localhost:3100 上。运行结束时会移除这个栈及其数据。要在多次运行之间保留它，自己启动并告知套件：

```bash
node apps/console/scripts/stack.mjs up --e2e
KAESO_E2E_STACK=running pnpm --filter kaeso-console e2e
```

各个 spec 前后依赖，从设置实例的 `01-public` 开始。CI 分五部分运行它们；除非 `.github/workflows/ci.yml` 中的 `PART_1`、`PART_2`、`PART_3` 或 `PART_4` 列出了新的 spec，它都会在第 5 部分运行。各部分的耗时应大致相同。自带数据的 spec 可以在任何部分运行，所以较长的 spec 会拆分成多个文件，并列在较短的部分中，例如手机宽度和布局偏移检查就按区域和宽度拆分。浏览器报告的任何错误（包括 `console.error`）都会让测试失败，所以 spec 从 `apps/console/e2e/support.ts` 导入 `test` 和 `expect`。每个 spec 都在 Chromium 中运行，导航 spec 还会在 Mac 应用所用的 WebKit 中运行。

端到端套件运行的是开发服务器，它没有构建把控制台拆分成的那些文件。首次加载套件在构建产物中为每一类页面各打开一个，使用 Chromium 和 WebKit、单元测试的数据，不需要网关，并让文件以每一种有影响的顺序到达：加载框架的文件在页面等待期间 React 的每一步到达，其他每个文件则最后到达。每次加载都必须以页面内容结束，并且不抛出任何错误：

```bash
pnpm --filter kaeso-console build
pnpm --filter kaeso-console first-load
```

新的页面类型加到 `apps/console/first-load/pages.ts`，它向网关请求的数据加到 `apps/console/src/test/first-load.ts`。

### 文档站点

单元测试和端到端套件使用 `apps/docs/e2e/fixtures/content` 中的 fixture 页面，从不使用真实页面，所以编辑文档永远不会让测试失败。`pnpm --filter kaeso-docs e2e` 针对 fixture 的生产构建运行 Playwright（包括 axe），覆盖每种语言和手机宽度。真实页面由 `pnpm --filter kaeso-docs check:content` 和构建检查。图示渲染器的测试在 Chromium 中绘制，因此 `pnpm test` 需要 Playwright 安装的 Chromium。

### UI 库与工作台

组件测试在 happy-dom 中使用 Testing Library 运行。通用组件在 [logicplanes/taso](https://github.com/logicplanes/taso) 中测试，Kaeso 自有的组件在这里测试。

工作台展示 Kaeso 自有组件的每种状态。它的端到端套件针对生产构建运行 Playwright，所以先运行 `pnpm build`。它在两种主题下用 axe 检查无障碍，并检查键盘操作和焦点环。它还检查令牌的字号阶梯、动效和几何尺寸，以及手机宽度下的每个组件页面。导航和媒体播放器的测试还会在 WebKit 中运行。

## Rust

先安装一次 Cargo 工具：

```bash
cargo install cargo-deny cargo-llvm-cov cargo-nextest sqlx-cli --locked
```

| 命令 | 检查内容 |
| --- | --- |
| `cargo fmt --all --check` | 格式（`rustfmt.toml`） |
| `cargo clippy --workspace --all-targets --all-features -- -D warnings` | lint，其中包括测试之外不允许 `unwrap`、`expect`、`panic!` 或会 panic 的索引（`Cargo.toml`、`clippy.toml`） |
| `cargo test --workspace --all-features` | 所有测试 |
| `cargo coverage-kpp` | 在 `cargo llvm-cov` 下运行 `kaeso-kpp` 和 `kaeso-codecs` 的测试，并检查其覆盖率阈值 |
| `cargo test --doc -p kaeso-kpp -p kaeso-codecs` | 两个 crate 的 README 中的示例，即它们在 docs.rs 上的文档，`cargo llvm-cov` 不会运行这些示例 |
| `cargo coverage-gateway` | 在 `cargo llvm-cov nextest` 下运行除 `kpp-conformance` 和 `xtask` 外所有其他 crate 的测试，每个测试在独立进程中且全部同时运行，并检查其覆盖率阈值。运行超过 5 分钟的测试会被停止并判为失败 |
| `cargo test -p xtask -p kpp-conformance` | 覆盖率命令不包含的仓库任务和一致性服务器 |
| `cargo deny check` | 每个依赖的许可证、安全公告、禁用项和来源（`deny.toml`） |
| `cargo deny --manifest-path crates/kaeso-codecs/Cargo.toml check` | KPP 更严格的政策：库中不允许运行时或 HTTP crate |
| `cargo sqlx prepare --workspace --check` | `.sqlx/` 中的离线查询数据与查询一致 |
| `cargo run -q -p kaeso-instance -- openapi \| diff - openapi.json` | `openapi.json` 是最新的 |

覆盖率命令是 `.cargo/config.toml` 中的别名，该文件也包含它们的阈值和排除的文件。需要数据库的测试在数据库不可用时会失败，而不是跳过。

`cargo coverage-gateway` 还会以小规模运行[网关基准测试](benchmark.md)的每个场景。出现仍然打开的流、未到达服务商的断开连接或无限增长的内存时它会失败，但从不因时间而失败。

`crates/kaeso-server/tests/server` 中的网关集成测试是一个测试可执行文件，每个文件是其中的一个模块，因此网关只需链接进去一次。`cargo test -p kaeso-server --test server limits::` 运行 `limits.rs` 中的测试。新文件需要在 `main.rs` 中有一行 `mod`；缺少这一行时，该可执行文件中的一个测试会失败。需要独占一个进程的测试留在 `crates/kaeso-server/tests` 中，各自成为一个可执行文件，例如 `crates/kaeso-server/tests/inline_media_memory.rs`，它统计所在进程的每一次内存分配。

`cargo sqlx prepare --check` 需要 `DATABASE_URL=postgres://kaeso:kaeso@127.0.0.1:55432/kaeso`，并且迁移已经执行。开发栈中的网关启动时会执行迁移；没有网关时，运行 `cargo sqlx migrate run --source crates/kaeso-store/migrations/postgres`。

`kaeso-kpp` 和 `kaeso-codecs` 在各自的 `Cargo.toml` 中用 `rust-version` 声明支持的最低 Rust 版本，CI 会用这个版本测试每个 crate。要自己验证，用 `rustup toolchain install <version>` 安装该版本，再运行 `cargo +<version> test --locked -p <crate>`。

### 测试数据库

每个测试都会在开发用的 PostgreSQL、ClickHouse 和 Valkey 上创建自己的数据库，因此测试可以并行运行而不共享状态。`kaeso-testkit` 负责命名和清理：

| 名称 | 创建者 | 删除时机 |
| --- | --- | --- |
| `t_<uuid>` | 测试中的 `TestServices::start`，或 `kaeso-testkit fresh-services --temporary` | 测试结束时（panic 时也会），或由清扫删除 |
| `dev_<uuid>` | `kaeso-testkit fresh-services`，供[从源码运行的网关](stack.md#从源码运行网关)使用 | 只能通过 `kaeso-testkit drop-services dev_<uuid>` 删除 |
| `tpl_<hash>` | 迁移变更后的第一个测试：一个已应用所有迁移的 PostgreSQL 数据库，每个测试的数据库都从它复制 | 从不删除；每组迁移保留一个 |

一个进程中的第一个测试会清扫超过六小时且不再使用的 `t_` 数据库。要保留失败测试的数据库，用 `KAESO_TEST_KEEP_DATABASES=1` 运行它，测试会输出这些数据库的名称。

### 快照与参考文档

有些测试与经过审阅的 `insta` 快照比较。快照变化时，审阅差异并更新依赖它的内容：

| 快照 | 内容 | 同时更新 |
| --- | --- | --- |
| `crates/kaeso-core/src/rights/snapshots/` | 每个权限和内置角色 | [权限](../concepts/rights.md) |
| `crates/kaeso-server/tests/server/snapshots/` | 每项设置及其默认值和说明 | [配置](../self-hosting/configuration.md)和 `deploy/kaeso.example.toml` |
| `crates/kaeso-codecs/tests/snapshots/` | 跨方言矩阵和决策矩阵的结果 | 该方言的映射页面（[KPP 内部实现](kpp/index.md#测试)） |
| `crates/kaeso-mail/src/snapshots/` | 每封邮件的文本和 HTML | |

另有三个测试守护文本。`crates/kaeso-server/tests/server/error_copy.rs` 按照[错误文案规则](architecture/gateway.md#错误消息)检查 Platform API 可能发送的每条消息。`crates/xtask/tests/docs_paths.rs` 检查根目录以及 `crates/`、`deploy/`、`e2e/`、`fuzz/` 和 `.github/` 中 Markdown 文件里的每个仓库路径和相对链接都指向存在的内容。`crates/kaeso-core/tests/supported_providers.rs` 检查[支持的服务商](../concepts/supported-providers.md)在每种语言中都列出了 `PROVIDERS` 中的每个服务商及其格式和主机，因此添加服务商时要在那里添加一行。

### 稳定性测试套件

`crates/kaeso-server/tests/server/stability` 让长时间运行、在后台运行或跨多个网关运行的功能经受线上安装会遇到的故障：

- 服务商挂起、缓慢输出、断开连接或成批拒绝；
- PostgreSQL、ClickHouse 和 Valkey 停止应答、拒绝连接、发生故障切换或丢失应答；
- 网关在操作中途崩溃，以及两个网关争抢同一项工作。

每个场景都检查同样的内容：每个状态都在限定时间内结束，不会重复计费或漏计费，取消后不再发送任何请求，Platform API 显示的就是存储的内容。运行 `cargo test -p kaeso-server --test server stability::` 即可执行。

| 工具 | 作用 |
| --- | --- |
| `kaeso_testkit::faults::FaultProxy` | 位于任意服务器前的 TCP 代理。它可以放行、拒绝、暂停、延迟或缓慢传递字节，断开已打开的连接，像故障切换那样冻结它们而让新连接通过，像卡住的服务器那样在某个请求之后不再接收该连接发来的数据，或者放行一个请求后丢失其应答 |
| `Stores` 和 `env_through` | 每个存储前各有一个故障代理，网关通过它们访问存储，而测试直接读取存储 |
| `Isolated` | 同一安装中运行在独立运行时上的另一个网关。`crash()` 会像进程被杀死那样结束它，测试据此检查另一个网关接管了什么 |
| 模拟服务商的标记 | 让服务商在应答前或流中途挂起、缓慢输出、断开连接或成批失败（[SDK 测试套件](#sdk-测试套件)） |

耗时数分钟的场景（例如包含 10,000 个条目的评估）标记为 `#[ignore = "stability: nightly"]`。每个拉取请求都会随网关测试运行其余场景。**Stability** 工作流每晚以及每次推送到 `prod` 时运行全部场景，与此命令相同：

```bash
cargo nextest run --profile stability -p kaeso-server --test server --run-ignored all -E 'test(/^stability::/)'
```

## 端到端测试

`e2e/` 中的套件用 `e2e/requirements.txt` 中固定版本的 OpenAI、Anthropic、Google Gen AI、ElevenLabs、TypeSafe 和 MCP 官方 Python SDK，测试 KPP 的编码器、网关、其 MCP 门户、全新实例和 Helm chart。先设置一次它们的虚拟环境：

```bash
python3 -m venv e2e/.venv
e2e/.venv/bin/pip install -r e2e/requirements.txt
```

### SDK 一致性

```bash
e2e/.venv/bin/pytest -q e2e/conformance
```

该套件检查 SDK 能否接受 KPP 编码器产生的一切。它会构建 `crates/kpp-conformance` 中的服务器 `kpp-conformance`，并在随机端口上启动。要使用通过 `cargo run --release -p kpp-conformance` 自己启动的服务器，设置 `KPP_CONFORMANCE_URL=http://127.0.0.1:8787`。

```mermaid
sequenceDiagram
  accTitle: 一次一致性测试请求
  accDescr: SDK 发送一个请求，其模型名指定源方言和 fixture。服务器用端点的编解码器解码请求，用源方言的编解码器把 fixture 解码为 KPP，再用端点的编解码器编码，并返回响应、流或错误，由 SDK 解析。
  participant SDK
  participant Server as kpp-conformance
  SDK->>Server: 请求，model "dialect:fixture"
  Note over Server: 用端点的编解码器解码
  Note over Server: 用源方言的编解码器<br>把 fixture 解码为 KPP
  Note over Server: 用端点的编解码器编码
  Server-->>SDK: 响应、SSE 流或错误
  Note over SDK: 解析
```

| 端点 | 编解码器 | SDK 调用 |
| --- | --- | --- |
| `POST /v1/messages` | `anthropic_messages` | `messages.create`、`messages.stream` |
| `POST /v1/messages/count_tokens` | `anthropic_messages` | `messages.count_tokens` |
| `POST /v1/chat/completions` | `openai_chat` | `chat.completions.create`、`chat.completions.stream` |
| `POST /v1/responses` | `openai_responses` | `responses.create`、`responses.stream` |
| `POST /v1/responses/input_tokens` | `openai_responses` | `responses.input_tokens.count` |
| `POST /v1/embeddings` | `openai_embeddings` | `embeddings.create` |
| `GET /v1/models`、`GET /v1/models/{id}` | 带 `anthropic-version` 请求头时为 `anthropic_messages`，否则为 `openai_chat` | `models.list`、`models.retrieve` |
| `POST /v1beta/models/{model}:{method}` | `gemini`；`embedContent` 和 `batchEmbedContents` 为 `gemini_embeddings` | `models.generate_content`、`models.generate_content_stream`、`models.count_tokens`、`models.embed_content`（`google-genai`） |
| `GET /v1beta/models`、`GET /v1beta/models/{id}` | `gemini` | `models.list`、`models.get`（`google-genai`） |
| `POST /v1/images/generations`、`/v1/images/edits`、`/v1/images/variations` | `openai_images` | `images.generate`（包括流式）、带上传文件的 `images.edit`、`images.create_variation` |
| `POST /v1/audio/speech` | `openai_speech` | `audio.speech.create`（音频和 `stream_format="sse"`） |
| `POST /v1/audio/transcriptions`、`/v1/audio/translations` | `openai_transcriptions` | 各种 `response_format` 及流式的 `audio.transcriptions.create`、`audio.translations.create` |
| `POST /v1/systemone` | `system_one`，JSON 和上传 | 带问题、资产、额外请求头和请求体字段的 `system_one`（`typesafe-sdk`），以及它的错误；到达它的 OpenAI 拒答 |
| `POST /v1/decisions` | `openai_decisions` | 带每种输入项、问题和缓存字段的 `decisions.create`，它的错误，以及跨格式到达的 System One 答案（`openai`） |
| `POST /v1beta/decisions` | `gemini_decisions` | 带每种内容块和问题类型的 `decisions.create`，它的错误和安全拦截，以及跨格式到达的其他格式的答案和拒答（`google-genai`） |
| `/v1/videos`、`/v1/videos/{id}`、`/v1/videos/{id}/remix`、`/v1/videos/{id}/content` | `openai_videos`，用每个视频方言的每个任务 fixture 回答 | `videos.create`（JSON 和带上传）、`videos.retrieve`、`videos.remix`、`videos.list`、`videos.download_content`、`videos.delete`、`videos.poll` |

每个生成类方言的每个响应和流式 [fixture](kpp/fixtures.md) 都会通过每个生成类端点，包括流式和非流式。测试把 SDK 解析出的内容与 KPP 解码出的内容（`GET /_expected`）比较，因此丢失文本、工具参数或可读推理的转换都会失败。测试还检查结构化输出仍是有效的 JSON，每个错误 fixture 都会以正确的状态码引发 SDK 的错误（`e2e/conformance/test_errors.py`）：OpenAI 和 Anthropic SDK 中为 `APIStatusError`，`google-genai` 中为 `APIError`。

模型列表的分页和过滤必须符合 SDK 的预期（`e2e/conformance/test_models.py`）。`GET /_scenarios` 列出服务器提供的每个场景。

### SDK 测试套件

```bash
e2e/.venv/bin/pytest -q e2e/sdk
```

该套件在开发数据库上用 SDK 测试网关。它会构建网关和 `kaeso-testkit`，启动模拟服务商和网关，并通过 Platform API 设置用户、项目、服务商密钥、模型和 API 密钥。测试覆盖流式传输、保活、工具、图片、PDF、推理、跨服务商的双向转换、Token 计数、嵌入、模型列表、每类错误、限额、SDK 重试和断开连接。`e2e/sdk/test_google_genai_sdk.py` 用 `google-genai` 测试 `/v1`（它的默认版本）和 `/v1beta`：在每个服务商上的生成和流式回复、带 Gemini 思考签名和带 Claude 思考的工具循环、Token 计数、嵌入、模型列表，以及 Gemini 的错误形式。`e2e/sdk/test_audio.py` 在 OpenAI 和 ElevenLabs 模型上运行 OpenAI SDK 的语音、转写和翻译调用；`e2e/sdk/test_elevenlabs.py` 用官方 `elevenlabs` SDK 测试 Kaeso：普通、流式和带时间戳的文本转语音、语音转文本、音效、对话、模型和声音列表，以及一个被拒绝的管理调用。`e2e/sdk/test_videos.py` 针对模拟服务商上的 SpaceX 和 MiniMax 任务运行 OpenAI SDK 的视频调用：`create_and_poll`、上传的第一帧、带 `Range` 的下载、Hailuo 文件 ID、remix、列表、删除以及被拒绝的调用。

模拟服务商（`crates/kaeso-testkit/src/mock_provider.rs`）根据请求中的标记选择回复：

| 标记 | 效果 |
| --- | --- |
| 提示中的 `[mock:fixture=NAME]` | 用服务商格式中的该 fixture 回复；`providers/<id>/<name>` 选择某个服务商的录制 |
| 提示中的 `[mock:gate=NAME]` | 挂起请求，直到测试打开闸门 |
| 提示中的 `[mock:steps=NAME]` | 先发送流的第一个事件，测试每推进一次闸门再发送一个 |
| 提示中的 `[mock:gen=N]` | 编造一个含 N 个 token 的回复，以每 4 个 token 一个文本增量的方式流式发送，速率为每秒 80 个 token，或 `[mock:tps=N]` 设定的速率 |
| 提示中的 `[mock:endless]` 与 `[mock:gen=N]` | 无限重复编造的流中的文本增量，每个增量在发送时才编码。速率超过每毫秒一个增量时，每毫秒的增量合为一个数据块发送 |
| 提示中的 `[mock:delta=C]` 与 `[mock:gen=N]` | 让编造的回复中每个文本增量至少有 C 个字符，而不是 16 个 |
| 提示中的 `[mock:events=N]` | 只发送流 fixture 的前 N 个事件并在那里结束流；与 `[mock:cut]` 一起使用时，连接在这些事件之后断开，而不是在流的一半之后 |
| 提示中的 `[mock:tag=NAME]` | 为流命名，使 `MockProvider::closed_at(NAME)` 返回它在结束前被关闭的时间 |
| 提示中的 `[mock:stall]` | 完整回复永不回答；流在第一个事件后停止且永不结束 |
| 提示中的 `[mock:slow=MS]` | 在流的第一个事件之后，每个事件前等待 MS 毫秒 |
| 提示中的 `[mock:silence=MS]` | 在流的第一个事件之后等待一次 MS 毫秒 |
| 提示中的 `[mock:fail=MODEL FIXTURE]` | 用该错误 fixture 回答发往该模型的请求；`stall` 永不回答，第三部分以毫秒为单位时会延迟这么久再回答 |
| 提示中的 `[mock:choose=N]` | 用选项 N（从 0 开始）回答决策请求中的每个选择题，概率取第一个选项平时得到的概率 |
| 提示中的 `[mock:refuse]` | 对决策请求中的每个问题都以拒绝作答 |
| 提示中的 `[mock:flaky=NAME N FIXTURE]` | 让携带它的前 N 个请求以该错误 fixture 失败（`drop` 表示连接中断），之后的请求正常回答 |
| 提示中的 `[mock:key-fail=PART FIXTURE]` | 让服务商密钥包含 PART 的请求失败，使密钥池中的一个密钥失败而另一个正常回答 |
| 批处理文件中的 `[mock:batch-running]`、`[mock:batch-fail]` | 让批处理保持运行，或用 400 回答该行 |
| xAI 视频或 ElevenLabs 图片生成提示词中的 `[mock:job=running]`、`[mock:job=unanswered]` | 每次询问该任务时都回答它仍在运行，或对它的每次询问都回答 503 |
| 以 `unserved-` 开头的模型 ID | 该格式的“模型不存在”错误 |
| 服务商密钥中的 `[mock:gate=NAME]` | 挂起 `GET /v1/models` 和 `GET /v1/models/{id}` |
| 服务商密钥中的 `[mock:models=absent]` | 两个模型端点都只返回一个裸 404 |
| 服务商密钥中的 `[mock:models=list-only]` | 只有 `GET /v1/models/{id}` 返回裸 404 |
| 服务商密钥中的 `[mock:models=list-refuses-key]` | `GET /v1/models/{id}` 返回裸 404，`GET /v1/models` 返回该格式的密钥错误 |
| 服务商密钥中的 `[mock:models=typesafe]` | `GET /v1/models` 返回 TypeSafe 自己的模型列表，`GET /v1/models/{id}` 返回裸 404，与 TypeSafe 相同 |
| 服务商密钥中的 `[mock:models=endless]` | 让 Anthropic 的模型列表停留在第一页 |

在 Cloudflare 的账户路径上，模拟服务商在 `…/ai/run/@cf/cloudflare/{model}` 以 Cloudflare 的封装回答 Clef；其中的 `[mock:error=NAME]` 选择 `system_one/providers/cloudflare-ai-gateway/errors/` 中的错误 `recorded-NAME`。

`MockProvider::gate()` 创建一个闸门并返回它的标记。`wait_for(n)` 在 `n` 个请求到达后返回，`open()` 放行所有请求。测试就是这样在不使用 sleep 的情况下让请求保持在进行中。

### MCP 门户测试套件

```bash
e2e/.venv/bin/pytest -q e2e/mcp
```

该套件在开发数据库上用官方 MCP Python SDK 测试项目的 [MCP 门户](../concepts/mcp-portal.md)。它启动需要密钥请求头的模拟 MCP 服务器（`kaeso-testkit mock-mcp`）和网关，然后通过 Platform API 用该请求头添加服务器。测试以协议版本 `2026-07-28` 以及通过 `2025-11-25` 的 `initialize` 握手列出并调用工具，并在请求日志中找到每次调用。测试还检查门户会拒绝项目关闭的工具和没有工具访问权限的密钥。

### 安装测试

```bash
e2e/.venv/bin/pytest -q e2e/install
```

该套件构建网关、模拟服务商、控制台和更新器的镜像，并以 `e2e/install` 中的覆盖配置从干净状态运行 `deploy/compose.yaml`。它完成首次启动设置，并用两个 SDK 调用该实例。它还检查 PostgreSQL 和 ClickHouse 没有授予网关不需要的权限，以及 Valkey 会拒绝不带密码的连接。

它还用上一个版本发布的 `compose.yaml` 启动该版本，再用当前构建替换它，一次手动进行，一次通过更新器的运行器进行。第三次运行会为切换停止该版本，再回退到它，就像更新器在切换失败时所做的那样。期间任何服务都不得变为不健康，之前的会话、密钥和请求日志必须仍然可用。

和真实实例一样，控制台镜像同时运行 Caddy。`KAESO_TEST_GATEWAY_IMAGE`、`KAESO_TEST_MOCK_IMAGE`、`KAESO_TEST_CONSOLE_IMAGE` 和 `KAESO_TEST_UPDATER_IMAGE` 使用已经构建好的镜像。

### Kubernetes 测试

```bash
e2e/.venv/bin/pytest -q e2e/kubernetes
```

这个套件检查 `deploy/helm/kaeso` 中的 Helm chart。`test_chart.py` 用 `helm template` 渲染它，与它所对应的 Compose 安装进行比较，并用 `kubeconform` 检查每个清单；它需要 `helm`，其中那一项测试还需要 `kubeconform` 及其 schema；`python e2e/kubernetes/schemas.py` 会一次性下载这些 schema，每个都来自固定的提交。`test_kind.py` 在 `kubectl` 当前上下文的集群中安装带内置数据存储及其 NetworkPolicy 的 chart，例如已加载镜像的 [kind](https://kind.sigs.k8s.io) 集群。它获取设置链接，向模拟服务商发送一个由请求日志记录的请求，检查哪些 Pod 能访问数据存储，在实例持续提供服务的同时升级它，把 Valkey 切换为 release 之外的实例，并把内置的 ClickHouse 关闭后重新启用。第二次安装只内置 Valkey，位于强制执行 restricted Pod 安全标准的命名空间中，PostgreSQL 和 ClickHouse 则位于 release 之外，迁移使用自己的服务账号。第三次安装在数据存储之前启动迁移，并使用首次启动被中断过的 ClickHouse 卷。只有设置 `KAESO_TEST_KIND=1` 时才运行。

## 模糊测试

`fuzz/` 为每个 KPP 解码器提供一个 [cargo-fuzz](https://rust-fuzz.github.io/book/cargo-fuzz.html) 目标 `decode_<dialect>`，为 SSE 解析器提供目标 `sse`，为 MCP 消息提供目标 `mcp`，为音频时长探测提供目标 `audio_length`，并为图片尺寸探测提供目标 `image_size`。解码器目标检查每个解码器接受任意字节都不会 panic，并且把结果编码为每种方言时也不会 panic。`sse` 目标检查无论输入如何切分，解析器都产生相同的条目。`mcp` 目标检查 Kaeso 读取的每条消息都能完整写回（重命名其工具之后也是如此），并且请求头的值解码后与编码前一致；它的种子语料是 `crates/kaeso-mcp/fixtures`。`audio_length` 目标检查任意字节要么得出不超过一天的时长，要么没有结果，且读取从不超出其上限。`image_size` 目标检查读出的尺寸从不为零，且再次读取时保持不变。`decode_openai_realtime` 目标检查任意文本要么被读作实时事件，要么以 `error` 事件被拒绝，并且 `session.update` 写回后与读入时一致。`fuzz/` 是一个独立的 Cargo 工作区，因此 `libfuzzer-sys` 永远不会进入库 crate。

每项变更都会检查这些目标能够构建，并且通过格式和 lint 检查：

```bash
cargo check --manifest-path fuzz/Cargo.toml --bins
cargo fmt --all --check --manifest-path fuzz/Cargo.toml
cargo clippy --manifest-path fuzz/Cargo.toml --all-targets -- -D warnings
```

运行这些目标需要 nightly 工具链和 cargo-fuzz：

```bash
rustup toolchain install nightly
cargo install cargo-fuzz
```

运行目标时，指定一个语料目录，并把该方言的 fixture 作为种子语料。`sse` 目标使用所有 fixture：

```bash
mkdir -p fuzz/corpus/decode_openai_chat
cargo +nightly fuzz run decode_openai_chat \
  fuzz/corpus/decode_openai_chat crates/kaeso-codecs/fixtures/openai_chat \
  -- -max_total_time=600 -rss_limit_mb=2048 -max_len=65536
```

**Fuzz** 工作流每晚让每个目标运行 10 分钟；每个修改 KPP、`crates/kaeso-mcp` 或 `fuzz/` 的拉取请求，则由两个作业分担各目标，让每个目标运行 30 秒。出现崩溃时它会失败，并把输入保存为制品：夜间为 `fuzz-crash-<target>`，拉取请求中为 `fuzz-crash-<shard>`。崩溃会写入 `fuzz/artifacts/<target>/`。用 `cargo +nightly fuzz run <target> <file>` 复现它，把它变成编解码器中的回归测试，然后修复编解码器。

## Mac 版应用

Mac 版 Kaeso 应用的单元测试位于 `apps/desktop/KaesoTests`。它们需要 Xcode 26 或更高版本以及 [XcodeGen](https://github.com/yonaskolb/XcodeGen)，后者根据 `project.yml` 生成 Xcode 项目。先生成项目，再以临时签名运行测试：

```bash
cd apps/desktop
xcodegen generate
xcodebuild test -project Kaeso.xcodeproj -scheme Kaeso \
  -destination "platform=macOS" CODE_SIGN_IDENTITY=-
```

`apps/desktop/AGENTS.md` 收录应用的规则，其中包括应用与控制台之间的桥接。[Mac 版 Kaeso 应用](../console/desktop-app.md)面向使用者介绍这款应用。

## Windows 和 Linux 版应用

Windows 和 Linux 版 Kaeso 应用位于 `apps/desktop-windows-linux`：`src-tauri` 中是一个 Rust crate，它不属于 Cargo 工作区，有自己的 `Cargo.lock`；`src` 中是实例选择器的页面。在 Linux 上，该 crate 需要 GTK 和 WebKitGTK（见[自行构建应用](../console/desktop-app-windows-linux.md#自行构建应用)）。先运行 crate 的检查，再运行页面的检查：

```bash
cargo fmt --check --manifest-path apps/desktop-windows-linux/src-tauri/Cargo.toml
cargo clippy --manifest-path apps/desktop-windows-linux/src-tauri/Cargo.toml --all-targets --locked -- -D warnings
cargo test --manifest-path apps/desktop-windows-linux/src-tauri/Cargo.toml --locked
cargo deny --manifest-path apps/desktop-windows-linux/src-tauri/Cargo.toml check
pnpm --filter kaeso-desktop test
```

用 `pnpm --filter kaeso-desktop app dev` 让应用连接页面的开发服务器启动，并在浅色和深色下，以英语、德语和中文查看您改动的每个窗口。应用跟随系统语言，因此在 Linux 上用 `LANGUAGE=de` 或 `LANGUAGE=zh_CN` 启动它。

`apps/desktop-windows-linux/AGENTS.md` 收录应用的规则。[Windows 和 Linux 版 Kaeso 应用](../console/desktop-app-windows-linux.md)面向使用者介绍这款应用。

## 持续集成

CI 工作流 `.github/workflows/ci.yml` 在每个拉取请求、每次推送到 `dev` 时运行，也在 Release 工作流中运行，后者在打标签之前运行全部作业。在拉取请求和合并组上，它的第一个作业判断哪些领域有改动，未改动领域的作业会被跳过。控制台、文档站点和工作台各自的套件（它们的单元测试和端到端测试，以及控制台的镜像）只在该应用、`packages/` 或工作区的 Node.js 配置有改动时运行，因此修改文档页面不会运行控制台的套件。网关的测试、镜像、安装测试和 Kubernetes 测试在构建网关所用的 crate 有改动时运行，只改动 `kaeso` 命令专用的 crate 时不运行；已发布的 crate 有各自的作业。如果某个文件会被另一部分的测试读取，例如控制台的错误文本，它也属于那一部分的领域；`scripts/ci-jobs.test.mjs` 列出了这些文件。GitHub 能提供的 Mac 很少，因此在 Mac 上运行的作业只在其测试的内容有改动时运行：Mac 版应用的作业在 `apps/desktop` 有改动时运行，`kaeso` 命令的作业在该命令、构建它所用的 crate 或打包它的脚本有改动时运行。两者在其所在的工作流有改动时也会运行。搭载 Apple 处理器的 Mac 最为稀缺，作业可能要等上几个小时，因此在拉取请求中，只有对 Mac 版应用的改动才会占用它：`kaeso` 命令在 Intel Mac 上构建、安装和升级；依赖、构建或打包有改动时，那里还会为 Apple 处理器编译它。在 `dev` 上由 **Arm Macs** 使用这些 Mac，因此那里的 CI 无需等待。其他每个作业都会在 `dev` 上运行，只有为该命令的压缩包写出校验和与清单的作业除外，因为它需要全部压缩包。在发布中，每个作业都在 **Tag** 之前运行。包含多项检查的作业会运行其中每一项，即使某一项已经失败，因此一次运行就能显示所有问题。对拉取请求的新推送会取消之前的运行。`dev` 上的运行会一直执行到结束，期间到来的推送中最新的一个随后运行，因此 `dev` 总有某个提交经过完整测试。

唯一必需的检查是 **CI**。当 **Changes** 和 **Repository checks** 通过，且其他每个作业都通过或被跳过时，它才通过。指向 `dev` 的拉取请求在它变绿之前无法合并（[合并](contributing.md#合并)）。

| 作业 | 运行内容 |
| --- | --- |
| Changes | 判断拉取请求改动了哪些领域 |
| Repository checks | 拉取请求没有改动[只由发布写入](releasing.md#mcp-视图)的文件；注释中没有 `TODO`、`FIXME`、`XXX` 或 `HACK` 备注，Markdown 代码块中没有注释；工作流有改动时运行 `actionlint` 和 `zizmor`；`deploy/` 有改动时对两个 Compose 文件运行 `docker compose config` |
| Rust checks | 对工作区和 `fuzz/` 运行 `cargo fmt` 和 `cargo clippy`，对模糊测试目标运行 `cargo check`，然后执行 PostgreSQL 迁移并运行 `cargo sqlx prepare --workspace --check` |
| Test KPP | `cargo coverage-kpp` 以及 `kaeso-kpp` 和 `kaeso-codecs` 的文档测试，在其中之一有改动时运行 |
| Test CLI | 在 macOS（Intel Mac）和 Windows 上运行 `cargo test -p kaeso-cli`；Linux 上随网关的测试一起运行，网关没有改动时则在 **Repository tooling** 中运行 |
| Minimum Rust version | 用各自的 `rust-version` 对每个 KPP crate 运行 `cargo check` 和 `cargo test` |
| Test gateway | 在开发栈上运行 `cargo coverage-gateway`，分为两个分片，另一个作业合并它们的行覆盖率，并按该别名的阈值检查 |
| Repository tooling | `node scripts/version.mjs check`、CI 各领域和发布工作流的测试，以及 `cargo test -p xtask -p kpp-conformance`；**Test gateway** 不运行时，还会运行 `kaeso` 命令、支持的服务商页面以及邮件中权限名称的测试，它们会读取文档和控制台 |
| Rust dependencies | 用工作区和 KPP 的政策运行 `cargo deny check`，在某个 `Cargo.toml`、`Cargo.lock` 或政策有改动时运行 |
| Advisories | `osv-scanner scan source --recursive .`：用 [OSV](https://osv.dev) 数据库检查每个锁文件（`Cargo.lock`、`fuzz/Cargo.lock`、Windows 和 Linux 版应用的 `Cargo.lock`、`pnpm-lock.yaml`、每个 `requirements.txt`，以及构建镜像中 Caddy 所用的 `go.mod`），覆盖所有严重级别。该数据库收录 GitHub、RustSec、PyPA 和 Go 的安全公告。在拉取请求中，只有锁文件或 `osv-scanner.toml` 改动时才运行 |
| Published crates | 为 `kaeso-kpp` 和 `kaeso-codecs` 运行 `cargo publish --dry-run` 和把警告视为错误的 `cargo doc`，并运行 `cargo semver-checks`：对照最近发布的版本检查是否适合次版本发布；在拉取请求中对照其基础提交检查是否适合补丁发布，除非它带有 `breaking` 标签 |
| Fuzz runs | KPP、`crates/kaeso-mcp` 或 `fuzz/` 有变化时，在两个作业中以每个目标 30 秒运行 **Fuzz** 工作流；推送到 `dev` 时不运行，由夜间运行覆盖 |
| SDK conformance | `pytest -q e2e/conformance` |
| SDK end-to-end and OpenAPI document | 构建一次网关，检查 `openapi.json` 是最新的，然后运行 `pytest -q e2e/sdk` 和 `pytest -q e2e/mcp` |
| Images（gateway、mock provider、updater、console） | 构建四个镜像；控制台的作业还检查其镜像以内容安全策略提供控制台。拉取请求和合并组用 `Cargo.toml` 中的 `pr` 配置构建三个 Rust 镜像，它像 `dev` 一样编译，只需一小部分时间；`dev` 和发布用 `release` 构建它们，在 `dev` 上 **Images (pull request cache)** 还会用 `pr` 再构建一次，以填充拉取请求读取的缓存。如果拉取请求没有改动构建某个镜像所用的任何内容，就直接从那里取用整个镜像 |
| Install test | 用这些镜像运行 `pytest -q e2e/install` |
| Kubernetes test | 在 kind 集群上用网关、模拟服务商和控制台的镜像运行 `pytest -q e2e/kubernetes` |
| TypeScript checks | 先运行 `pnpm knip`，再同时运行 `pnpm format:check`、`pnpm lint` 和 `pnpm i18n`，最后运行 `pnpm typecheck` |
| TypeScript test | `pnpm test`：UI 库在一个作业中，令牌、文档站点、工作台、脚本、MCP 视图以及 Windows 和 Linux 版应用的页面在另一个作业中，控制台分三个分片，其覆盖率由另一个作业合并并检查 |
| TypeScript build | `pnpm build`、`pnpm licenses:check` 和 `pnpm release:check`；其摘要说明网关内置的 [MCP 视图](releasing.md#mcp-视图)是否就是这些源代码构建出的视图。在拉取请求中，`node scripts/public-api.mjs` 把 npm 包与最新版本对比：属性、导出、令牌或导入路径若已消失、变为必填或接受的值变少，任务就会失败，除非 `scripts/public-api-accepted.json` 写明下一个次版本为什么可以移除它 |
| End-to-end console、docs 和 workbench | 每个包的 `e2e`；控制台分五部分，其中一部分还会构建控制台并运行其首次加载套件，工作台分多个分片，其无障碍检查和 WebKit 测试各在单独的作业中运行 |
| App for Mac | 在最新的 macOS 镜像上使用 Xcode 27：检查 Xcode 项目没有被提交，用 XcodeGen 生成项目，并以临时签名运行[应用的测试](#mac-版应用) |
| App for Linux、App for Windows | [应用的检查](#windows-和-linux-版应用)，然后构建软件包：Linux 上是 deb、rpm 和 AppImage，并且安装后的 deb 必须能启动；Windows 上是安装程序。软件包即产物 `desktop-linux` 和 `desktop-windows` |

需要已构建的 `packages/tokens` 和 `packages/ui` 的作业会从缓存中恢复构建结果，缓存键是构建所读取的每个已跟踪文件的内容；内容是新的时才构建它们。

端到端分片失败时，**End-to-end console report** 或 **End-to-end workbench report** 作业会把各分片的结果合并成一份 HTML 报告，即制品 `playwright-console` 或 `playwright-workbench`。

有八个工作流按计划运行：

- **Fuzz** 每晚运行，见[模糊测试](#模糊测试)。
- **Arm Macs** 每晚运行，并在推送到 `dev` 的改动涉及 Mac 版应用或 `kaeso` 命令时运行：在搭载 Apple 处理器的 Mac 上运行应用的测试，并构建、安装和升级该命令。
- **Stability** 每晚以及每次推送到 `prod` 时运行：完整的[稳定性测试套件](#稳定性测试套件)，包括耗时数分钟的场景。
- **Gateway trial** 每晚运行，并在改动录制过程或镜像构建方式的拉取请求上运行：像发布版本一样，在 amd64 和 arm64 上用[录制的性能配置文件](releasing.md#网关的性能配置文件)构建网关，但不发布任何内容。如果该网关处理每个请求时都会单次复制超过 10 KiB 的数据，该工作流就会失败，计数由 `scripts/benchmark/count-copies.sh` 完成：请求的 future 应直接在各自的 Box 中构建，而是否真的如此，只有从最终的程序中才能看出。
- **Audits** 每小时运行一次：对工作区和 KPP 运行 `cargo deny check`，并对每个锁文件运行 **Advisories** 的 OSV 检查。即使没有任何改动，`dev` 上某个依赖出现新的安全公告时，也会在发布后的一小时内让一次运行失败，大约与 GitHub 的 Dependabot 警报同时。
- **Pinned tools** 每周一运行，从不在拉取请求上运行。如果 Dependabot 无法读取的某个工具有了发布至少七天的新版本，它就会失败，并列出固定该工具版本的每一处：Helm 等下载、`cargo install --version`、`tool: name@version`、Mac 版应用的 Swift 包、Node.js 和 pnpm。登录 `gh` 后，在本地运行 `node scripts/pinned-tools.mjs` 可以进行同样的检查。有意保留旧版本的工具连同原因和日期写在脚本的 `HELD` 中。如果脚本无法读取某个固定的版本，它的测试也会失败。
- **Codex types** 每天早上运行，从不在拉取请求上运行。它从 Codex 最新版本的源代码中读取 Codex 所知的输入项、内容部分、工具、请求字段、推理强度和流事件，以及每个项、部分和工具有哪些字段、哪些字段可以缺少，并与 `crates/kaeso-core/tests/coding_apps/types.json` 比较。如果有新的内容，或者某项内容已不在脚本读取的位置，运行就会失败，并创建一个列出这些内容的 issue，每个版本一个。只要该 issue 仍处于打开状态，之后的运行就会通过。`node scripts/codex-wire.mjs --renew` 会写入新的列表。对于 Codex 发送的内容，之后测试 `coding_apps` 会一直失败，直到旁边的 `cases.json` 中有包含每种新类型和新字段的请求，它的快照则显示每个提供商会收到什么。流事件 Codex 只读取，因此没有测试会要求新的事件：请检查 Kaeso 的流是否需要它。
- **Scorecard** 每周二以及每次推送到 `dev` 后运行。[OpenSSF Scorecard](https://scorecard.dev) 检查仓库的安全实践，例如固定版本的 Action、令牌权限和分支保护。它会发布评分，并在 **Security › Code scanning** 下显示其发现。

**Unstarted jobs** 在 CI、Arm Macs 或 Release 运行失败后运行。如果大约 15 分钟内没有机器接手某个作业（多半是需要 arm64 Mac 的作业），GitHub 会将其作为已取消结束，整个运行也随之失败。如果这是该运行唯一的问题，并且其分支没有更新的运行，该工作流会重新启动这些作业，最多六次。有其他失败的运行，或被人取消的运行，则保持原样。在发布中，受保护环境的作业会再次等待您批准，该工作流总共等待三个半小时。

**Claude Security** 在仓库变量 `CLAUDE_SECURITY` 为 `on` 时，在本仓库分支发起的每个非草稿拉取请求上运行，Dependabot 的拉取请求除外。[Claude Security 插件](https://code.claude.com/docs/en/claude-security)扫描改动中的漏洞并发布一条评审，有修复建议时一并附上。严重或高危的发现会使该作业失败；来自 fork 的拉取请求不经扫描即通过，因为它们的运行拿不到机密和变量。每次扫描都按机密 `ANTHROPIC_API_KEY` 中的 Claude API 密钥计费。

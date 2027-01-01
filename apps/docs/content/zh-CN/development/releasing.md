---
title: 发布
description: 版本号和变更日志的规则，以及维护者如何制作、发布和部署一个版本。
order: 11
---

Kaeso 作为一个整体发布。网关、控制台、KPP 的 crate 和 UI 库的软件包共用一个版本号，Release 工作流运行一次就会发布全部内容。只有维护者制作版本；贡献者从不创建标签或版本。

只要 `dev` 中有面向 Kaeso 使用者和运维者的变更且 CI 通过，每周都会发布一个小版本：有进行中的预发布时发布下一个预发布版本，否则发布下一个补丁版本。包含破坏性变更的版本由维护者决定何时发布。

## 版本号

版本号遵循[语义化版本](https://semver.org/lang/zh-CN/)。需要运行 Kaeso 的人手动操作的版本（例如无法自动运行的迁移）是主版本。预发布版本会加上 `-rc.` 和编号，例如 `0.2.0-rc.1`。[Mac 版应用](#mac-版应用)根据版本号计算构建号，因此 **Validate** 会拒绝其他后缀、大于 99 的次版本号或修订号，以及大于 98 的候选版本号。Git 标签是 `v` 加版本号，例如 `v0.2.0`。

同一版本的网关和控制台是配套的。该版本的 `compose.yaml` 把两个镜像固定在这个版本以及该版本构建出的摘要，控制台也只认它所属网关的 Platform API。

## 仓库中的版本号

根目录的 `package.json` 保存版本号，只有发布才会修改它，使用的命令是 `node scripts/version.mjs set <version>`。这条命令把版本号写入每个必须写明它的文件，即其他 `package.json` 文件、根目录的 `Cargo.toml`、`Cargo.lock`、`fuzz/Cargo.lock`、Windows 和 Linux 版应用的 `Cargo.lock`、`openapi.json`、`deploy/compose.yaml`、Helm chart 的 `Chart.yaml`、`deploy/` 和根目录中的平台模板，以及各插件的清单文件。它还会更新 `kaeso-kpp` 和 `kaeso-codecs` 的 README 中的依赖行。`node scripts/version.mjs files` 会列出这些文件。

其他地方都读取版本号，而不是写死它。页面写 `\{{version}}`，网关读取 `env!("CARGO_PKG_VERSION")`，生成的文件读取各自的 `package.json`。`node scripts/version.mjs check` 是 `pnpm test` 的一部分，只要当前版本号出现在其他任何地方就会失败，并指出文件和行号。

## 分支

| 分支 | 说明 | 谁来修改 |
| --- | --- | --- |
| `dev` | 默认分支，所有工作都合并到这里 | 只能通过拉取请求（[合并](contributing.md#合并)） |
| `prod` | 最新版本打了标签的提交，或即将成为新版本的提交 | 维护者，始终以快进方式 |
| `hotfix/X.Y.Z` | 针对最新版本的修复，从其标签创建 | 维护者，并由其推送到 `prod` |
| `claude-plugin` | 最新版本的提交，Claude 的插件目录从这里读取 Claude Code 插件 | Release 工作流的 Tag 作业，始终以快进方式 |

`dev` 和 `prod` 不能删除或强制推送，只有维护者能推送到 `prod`，`v*` 标签不能移动或删除。

## 变更日志

`CHANGELOG.md` 遵循 [Keep a Changelog](https://keepachangelog.com/zh-CN/1.1.0/)，拉取请求从不修改它。Release 工作流根据上一个已发布版本以来合并的拉取请求写出每个版本的分节。打了标签但从未发布的版本（[撤回版本](#撤回版本)）会把它的分节交给下一个版本，它的手动步骤也在那里生效。每个拉取请求合并时的标题成为它的那一行，并附上拉取请求的链接，标签决定这一行放在哪里。

合并时的标题就是该拉取请求在 `prod` 上的 squash 提交的主题行，因此合并后再编辑拉取请求不会改变任何内容。对于以其他方式合并的拉取请求，则取合并那一刻的标题。GitHub 不再提供被封禁或被标记账号的拉取请求；这类拉取请求的条目只来自它的 squash 提交，没有标签，因此由标题的第一个词决定所在分节，也不归入任何主题。在 `[Unreleased]` 下写一行并链接它，即可把它放到合适的位置；没有这一行时，如果该拉取请求不是由 GitHub 以 squash 方式合并的，或其编号对应的是议题，发布会停止。

带 `internal` 标签的拉取请求会被省略。Dependabot 的更新合并为一行“Dependencies updated”。带 `breaking` 标签的拉取请求还会在分节顶部单独列出。

要自己撰写版本说明，在 `dev` 上的 `CHANGELOG.md` 中把内容写在 `[Unreleased]` 下。发布时会先列出这些行，再为每个没有被其中任何一行以 `[#42](…/pull/42)` 形式链接的拉取请求添加一行。这适合说明需要比标题更详细的版本，也适合热修复，因为热修复的提交没有拉取请求。以 `[GHSA-…](…/security/advisories/GHSA-…)` 形式链接本仓库安全公告的行，由它写成的条目会保留该链接，与拉取请求的链接一样。

如果仓库的 `release` 环境配置了机密 `LOG_AI_KEY` 和 `RELEASE_NOTES_API_URL`，模型会根据已合并的拉取请求起草这一分节。工作流通过该 URL 上维护者的 Kaeso 实例调用模型。模型按合并时的样子读取每个拉取请求：squash 提交的主题行和正文，或以其他方式合并的拉取请求的各个提交，其中的 HTML 注释会先被去掉。只有当关联议题的作者对仓库有写权限时，模型才会看到该议题的标题。

它会原样保留 `[Unreleased]` 下的内容。之后模型会以编辑的身份，对照拉取请求把草稿审阅一遍：拉取请求没有说过的内容、被省略或合并的条件，以及被标为破坏性但并不需要任何人采取行动的更改。审阅后的草稿通过所有检查时就采用它，否则保留第一版草稿。如果第一版草稿未通过检查或请求失败，发布会改用标题。要在不修改任何文件的情况下预览下一个版本的说明：

```bash
pnpm release:notes --dry-run --since v{{version}} --head origin/dev
```

在同一版本的预发布之后发布稳定版本时，会把预发布的各分节合并为一个，因此稳定版本的说明涵盖自上一个稳定版本以来的全部内容。

GitHub 发布页先给出一句话、两到三个亮点和破坏性变更。然后在各自的标题下（例如 **Added**、**Changed**、**Removed** 或 **Fixed**）列出该分节的每一条。每条一行，附带其主题、拉取请求和安全公告。最后是贡献者，以及指向完整更新日志和比较视图的链接。

开头部分由模型在撰写分节时一并写出；没有模型时，发布页没有亮点，破坏性变更只保留第一句。上面的预览会在说明之后输出 GitHub 发布页的内容。

### 说明中可以写什么

说明中的每一行，无论来自模型还是标题，都要通过这些检查：

- 不含地址：没有 URL、电子邮件地址或 IP 地址。
- 除 `kaeso.app` 及其子域名、`github.com/logicplanes/kaeso` 和 `ghcr.io/logicplanes` 上的 Kaeso 镜像外，不含主机名。`crates.io` 可以不带路径出现。以常见顶级域名（例如 `.com` 或 `.example`）结尾的名称算作主机名，在代码片段中也一样。
- 不含 `ghcr.io/logicplanes/` 以外的镜像引用。以镜像仓库开头的名称（例如 `docker.io/example/kaeso-gateway:1.4.0`）、带摘要的名称（例如 `example/kaeso-gateway@sha256:…`）以及跟在 `FROM` 或 `image:` 后面的名称都算作镜像。`google/gemma-4-31b-it:free` 这样的模型 ID 是可以的。
- 不含 `| sh` 或 `curl … | jq` 这样的 shell 管道，也不含 `curl -fsSL` 或 `wget` 这样的下载命令。
- 不含拉取、安装或运行某个东西的命令：`docker run`、`docker pull`、`npx`、`pnpm dlx`、`npm install`、`npm i` 或 `pip install`。
- 不含设置环境变量的指示，例如 `set KAESO_…`、`export KAESO_…` 或 `KAESO_…=…`。提到某个设置项是可以的。

经过一次修正后仍未通过的草稿会改用标题。未通过检查的标题会让 **Prepare** 任务停止，并指出对应的拉取请求。请在 `dev` 上的 `[Unreleased]` 下为它写一行并链接该拉取请求，然后重新运行 Release。

### 打标签前的审阅

每个使用机密、写入仓库或发布内容的任务都在 `release` 环境中运行（[Mac 版应用](#mac-版应用)的任务在 `release-macos` 中运行，[Windows 和 Linux 版应用](#windows-和-linux-版应用)的任务在 `release-desktop` 中运行），因此都要等待维护者批准。批准 **Release notes** 后，模型开始起草。随后 **Prepare** 写出变更日志和网关内置的 [MCP 视图](#mcp-视图)，为文档和展示站点中自上次发布以来有改动的页面[标注日期](architecture/docs-site.md#日期)，并在其摘要中显示该分节和 GitHub 发布页，内容与发布时完全一致。

之后 **Tag** 等待您的批准，所以请先阅读摘要。如果其中有任何问题，请拒绝 **Tag**，在 `dev` 上修正原因，然后重新运行 Release。

### 标签

| 标签 | 在变更日志中 |
| --- | --- |
| `added`、`changed`、`deprecated`、`removed`、`fixed`、`security` | 所在分节，例如 Added。没有类型标签时由标题的第一个词决定：Add、Fix、Remove 等，其他词归入 Changed |
| `breaking` | 还会作为破坏性变更列在顶部 |
| `internal` | 省略 |
| `area: gateway`、`area: kpp`、`area: console`、`area: cli`、`area: desktop`、`area: ui library`、`area: documentation`、`area: self-hosting` | 分节中的主题。只有恰好一个领域标签时才会设置主题 |

**Labels** 工作流在每次推送时按 `.github/labeler.yml` 根据改动的文件设置领域标签和 `internal`。来自 fork 的拉取请求不运行该工作流，其标签由维护者设置。手动设置的标签只保留到下一次推送。当标题的第一个词选不中正确的分节时，维护者会设置类型标签；当升级需要使用者做出改动时，维护者会设置 `breaking`。

## 制作一个版本

1. 确认 `dev` 已就绪：CI 为绿色，每个已合并的拉取请求都有它那一行所需的标签，并且[完成变更之前](testing.md#完成变更之前)列出的检查全部通过。
2. 刷新模型数据，让全新实例以最新的模型和价格启动，并通过拉取请求把结果合并到 `dev`：

   ```bash
   cargo xtask kpmr
   ```

3. 以快进方式把 `dev` 推送到 `prod`：

   ```bash
   git switch dev
   git pull --ff-only
   git push origin dev:prod
   ```

4. 在 `prod` 上用版本号运行 Release 工作流。如果版本需要手动步骤，在工作流的输入中勾选 **manual**，这样更新器永远不会安装它。修改 `docker-proxy` 或 `docker-filter` 服务、`docker_filter` 卷或 `docker` 网络的版本会自动标记为需要手动操作。当 `docker-filter` 需要比以前允许更多时，也请勾选 **manual**，因为实例会保持安装程序启动的过滤器：

   ```bash
   gh workflow run release.yml --repo logicplanes/kaeso --ref prod \
     -f version=0.2.0
   ```

   运行中的任务等待批准时，逐一批准。批准 **Tag** 之前，先阅读 **Prepare** 摘要中的说明（[打标签前的审阅](#打标签前的审阅)）。

5. 把版本带到 `dev` 和 `prod`。运行中的 **Tag** 作业会尝试把 `prod` 快进到版本提交，**Sync dev** 作业会尝试把版本合并到 `dev`。它们的令牌无法绕过这两个分支的规则，所以两者通常都以警告结束，并给出需要运行的命令。手动推送即可，维护者对规则的豁免允许这样做：

   ```bash
   git fetch origin --tags
   git push origin v0.2.0^{commit}:refs/heads/prod
   git switch dev
   git pull --ff-only
   git merge --no-ff -m "Merge release 0.2.0 into dev" v0.2.0
   git push origin dev
   ```

   claude.ai 上的插件目录从 `claude-plugin` 读取 Claude Code 插件。只有 Tag 作业会移动这个分支，每次都移到版本提交，因此目录对每个版本只检查一次。在目录的开发者门户中，插件的 **Tracked branch or tag** 始终设为 `claude-plugin`。

6. 从该版本的标签部署网站（[部署网站](#部署网站)）。

如果运行因为 `prod` 还没有上一个版本而停止，先像第 5 步那样把它的标签合并到 `dev`，再重复第 3 步。如果某个发布作业失败，重新运行这次运行中失败的作业即可。每个作业都会跳过已经发布的内容；GitHub 版本作业会替换它已创建的版本中的资产和说明。

一个版本会发布：

| 位置 | 内容 |
| --- | --- |
| GitHub Releases | `vX.Y.Z` 及其说明，以及 `compose.yaml`、`install.sh`、`kaeso.example.toml`、`env.example`、`release.json`、Helm chart、npm 压缩包、`.crate` 文件、构建网关镜像所用的[录制性能配置文件](#网关的性能配置文件)、[Mac 版应用](#mac-版应用)、[Windows 和 Linux 版应用](#windows-和-linux-版应用)和 [`kaeso` 命令](#kaeso-命令) |
| GitHub Container Registry | 面向 `linux/amd64` 和 `linux/arm64` 的 `kaeso-gateway`、`kaeso-console` 和 `kaeso-updater`，带构建来源证明和软件物料清单（SBOM）；以及作为 `charts/kaeso` 的 Helm chart，带构建来源证明（[Kubernetes](../self-hosting/platforms/kubernetes.md)） |
| crates.io | `kaeso-kpp` 和 `kaeso-codecs` |
| npm | `@logicplanes/kaeso-ui` 和 `@logicplanes/kaeso-tokens` |
| Amazon S3 | `deploy/aws/quick-server.yaml` 和 `managed.yaml`，位于 `https://kaeso-cloudformation.s3.amazonaws.com/vX.Y.Z/`，稳定版本还会放到 `latest/`，"在 AWS 上启动"按钮打开的就是它（[AWS](../self-hosting/platforms/aws.md)） |

稳定版本发布后，可以与前一个版本进行基准测试对比，结果随后发布到 [kaeso-benchmarks](https://github.com/logicplanes/kaeso-benchmarks) 仓库（[版本基准测试](benchmark.md#版本基准测试)）。

镜像以版本号作为标签；稳定版本还会打上 `MAJOR.MINOR` 和 `latest`，从 1.0.0 起还有 `MAJOR`。

### 干净构建

发布作业不会恢复任何可能由其他运行写入的缓存。镜像以 `no-cache` 构建，pnpm 和 Cargo 从空的存储开始；Windows 和 Linux 版应用会自行构建 UI 库，而不是从缓存恢复。`scripts/release-caches.test.mjs` 会对每个发布作业检查这一点。npm 软件包从不运行生命周期脚本的安装中打包。**crates.io build** 作业在没有发布令牌的情况下打包并编译 `kaeso-kpp` 和 `kaeso-codecs`。随后 **crates.io** 作业持有令牌，用 `cargo publish --no-verify` 上传它们，因此不会运行任何构建脚本。

### 网关的性能配置文件

发布的 `kaeso-gateway` 镜像使用录制的性能配置文件构建（配置文件引导优化）：编译器从一次运行中得知请求会经过哪些代码，并据此排列和内联这些代码。Kaeso 的行为不变。其他所有构建，例如从检出的代码运行 `docker build`，或拉取请求的镜像，都不使用性能配置文件。

- **为每个版本录制。** 性能配置文件只适用于录制时的源代码、版本号、编译器和架构，因此仓库中不保存任何性能配置文件。**Gateway profile** 作业与 **Checks** 同时进行，分别在 amd64 和 arm64 上原生录制；没有它们，就不会打标签。
- **录制过程。** `scripts/record-gateway-profile.sh` 构建一个会统计自身运行情况的网关，把它放在模拟服务商之前，并向它发送 `crates/kaeso-bench/src/workload.rs` 中的请求：OpenAI Chat Completions、OpenAI Responses、Anthropic Messages 和 Gemini 的流式与非流式请求、它们之间的转换、工具调用、长会话、嵌入、语音合成、别名路由、限制、护栏和 MCP 门户；先开启请求日志并通过 TLS 连接服务商，再在两者都关闭的情况下重复一遍。任何请求失败，或者护栏、掩码、MCP 服务器、请求日志没有收到相应请求时，录制都会停止。重排序和图像等少数请求是有意排除的：每晚的试运行用它们检查录制中从未出现的请求不会变慢。这些作业拿不到机密，也没有写入权限，被录制的网关所在的网络无法访问外部。
- **不匹配的性能配置文件会中止发布。** 编译器本身只会发出警告。`deploy/gateway-profile.sh` 会拒绝缺失或为空的性能配置文件、校验和不符的性能配置文件，以及为其他源代码、编译器、架构或 Cargo 配置录制的性能配置文件。构建完成后，如果编译器找到的函数不足录制中运行过的函数的 95%，它会拒绝这个网关。
- **每晚试运行。** **Gateway trial** 工作流在两种架构上完成以上全部步骤而不发布任何内容，把网关与不使用性能配置文件构建的网关进行比较，并对其镜像运行端到端测试。改动录制过程或镜像构建方式的拉取请求也会运行它；`gh workflow run gateway-trial.yml --ref dev` 可以手动启动。

每个版本都附带两个性能配置文件：`kaeso-gateway-profile-amd64.tar.zst` 和 `kaeso-gateway-profile-arm64.tar.zst`，各含一个 `gateway-profile.txt`，列出其源代码、编译器和 SHA-256。用它们可以自行构建该版本的镜像：

```bash
tag=v0.2.0 arch=amd64
git clone --depth 1 --branch "$tag" https://github.com/logicplanes/kaeso.git
cd kaeso
gh release download "$tag" --repo logicplanes/kaeso --pattern "kaeso-gateway-profile-$arch.tar.zst"
tar --zstd -xf "kaeso-gateway-profile-$arch.tar.zst"
docker build -f deploy/gateway.Dockerfile --platform "linux/$arch" \
  --build-arg VERSION="${tag#v}" --build-arg PROFILE=dist \
  --build-arg PGO="$(sed -n 's/^sha256=//p' "gateway-profile-$arch/gateway-profile.txt")" \
  --build-context profile="gateway-profile-$arch" .
```

### 提交与证明

运行从 `prod` 的提交开始。版本需要变化时，Tag 作业会在其上提交 `Release X.Y.Z`，并把这个提交标记为 `vX.Y.Z`。这个版本提交只修改 `CHANGELOG.md`、`apps/docs/lastmod.json` 和 `apps/showcase/lastmod.json` 中的页面日期、[MCP 视图](#mcp-视图)，以及 `node scripts/version.mjs files` 列出的文件。提交之前，Tag 作业会检查该视图与另一个作业构建的视图相同，并检查除 `CHANGELOG.md` 和页面日期外的其他修改，与 `node scripts/version.mjs set` 在单独作业中写出的内容完全相同。

Tag 作业推送标签后，会把 `prod` 快进到版本提交；推送失败时，由您在第 5 步完成。它还会把 `claude-plugin` 快进到版本提交，失败时在摘要中给出相应命令。每个镜像、软件包和资产都从该标签构建。

`gh attestation verify` 和更新器会检查镜像和 `release.json` 的证明。这些证明指明运行开始时的提交，因为 GitHub 是为这次运行签名的；`release.json` 也指明同一个提交。每个镜像内由 BuildKit 写入的构建来源，则把标签的提交指明为来源。因此，标签的提交要么就是被证明的提交，要么是紧挨其上的版本提交，且只修改版本号和更新日志。

### 为版本签名

GitHub 版本作业会用 `crates/kaeso-update/data/release-keys.txt` 中的每个密钥为 `release.json` 签名，并把签名作为 `release.json.sig` 附上（`scripts/release-signature.mjs`）。列表的每一行是 `<key id>:<base64 Ed25519 key>` 或 `<key id>:ml-dsa-87:<base64 ML-DSA-87 key>`，私钥则是 release 环境的机密 `KAESO_RELEASE_SIGNING_KEYS`，格式为 PEM。只要该机密缺少某个列出密钥的私钥，作业就会停止，这样就不会有缺少更新器所需签名的版本发布出去。内置了列表中密钥的更新器，会拒绝没有每个密钥有效签名的 `release.json`；列表为空时，作业不签名。

生成一对密钥，把私钥文件放在代码仓库之外，并存入机密：

```bash
node scripts/release-signature.mjs keygen kaeso-release-1 ~/kaeso-release-1.pem
gh secret set KAESO_RELEASE_SIGNING_KEYS --env release --repo logicplanes/kaeso < ~/kaeso-release-1.pem
```

该命令会打印两行公钥，供写入 `release-keys.txt`。请通过拉取请求加入它们，并在下一个版本之前设置好机密；首批带有这些密钥的更新器会验证该版本。

## MCP 视图

`crates/kaeso-server/assets/mcp-stats.html` 是 Kaeso 的 MCP 服务器用来显示用量统计的页面，由 `apps/mcp-views` 和 UI 库构建成一份文档。网关原样内置它，因此 `cargo build` 不需要 Node.js。

只有发布会写入它。对 UI 库的改动几乎都会产生不同的页面，如果每个拉取请求都带上自己的页面，它们之间就总会冲突。**Prepare** 用该发布的源代码构建这个页面，**Check the MCP view** 会独立地再构建一次。只有两者逐字节相同，**Tag** 才会继续，因此每次发布（包括预发布版本）的网关都内置由其自身源代码构建的页面。

在两次发布之间，从 `dev` 构建的网关显示上一次发布的页面。CI 仍会为每个拉取请求构建并检查新页面，在 **TypeScript build** 的摘要中说明两者是否不同，并拒绝修改该文件的拉取请求。要在网关中试用您的页面，请运行 `pnpm --filter kaeso-mcp-views build` 和 `pnpm --filter kaeso-mcp-views embed`，并在提交前还原该文件。

## Mac 版应用

Release 工作流的 **App for Mac** 任务在 macOS 运行器上用 `apps/desktop/scripts/package.sh` 从标签构建 [Mac 版 Kaeso 应用](../console/desktop-app.md)。应用自带 [`kaeso` 命令](#kaeso-命令)，因此该任务会等待 **CLI** 任务，并把它们的两个 macOS 归档合并为一个适用于两种处理器的文件放入应用（`apps/desktop/scripts/command.sh`）。它用 Developer ID 和强化运行时为应用签名，交由 Apple 公证，并把公证票据附加到应用和 `Kaeso-X.Y.Z.dmg` 上。对于稳定版本，`apps/desktop/scripts/appcast.sh` 随后为 Sparkle（应用的更新器）签名磁盘映像，并写出附带 GitHub 发布说明的 `appcast.xml`；对于选择在安装更新前先被询问的用户，应用会显示这些说明。**Attest the app for Mac** 为磁盘映像记录构建来源证明，**GitHub release** 会等待这两个任务，再把磁盘映像和 `appcast.xml` 与其他文件一起放进发布页：已发布的版本不再接受新文件。

已安装的应用从最新版本读取 `appcast.xml`，而最新版本从来不是预发布版本。预发布版本只有磁盘映像，没有 `appcast.xml`，因此不会有应用把它作为更新提供。不带应用发布的稳定版本会保留上一个版本的 `appcast.xml`，因此已安装的应用总能找到更新源。

在它之前，**Signing secrets of the app for Mac** 任务先在 Ubuntu 上运行。只要缺少下面的某个机密或变量，它就会在摘要中列出缺少的项，**App for Mac** 会被跳过，不再等待 macOS 运行器，版本照常发布，但不带应用。两个任务都在 `release-macos` 环境中运行，因此带应用的发布会请求您批准两次。如果应用构建失败，或 Apple 没有完成公证，就不会发布任何内容：请重新运行失败的任务。

要发布在别处签名并公证的应用，请在运行 Release 之前，把 `Kaeso-X.Y.Z.dmg` 及其 `appcast.xml` 放进草稿版本 `vX.Y.Z`。**GitHub release** 会把自己的文件加入草稿，保留草稿中的 `appcast.xml`，然后发布它。这样加入的磁盘映像没有来自该工作流的构建来源证明：

```bash
gh release create v0.2.0 --repo logicplanes/kaeso --draft --title "Kaeso 0.2.0" Kaeso-0.2.0.dmg appcast.xml
```

### 设置应用的发布

在一台装有 Apple Developer 团队的“Developer ID Application”证书的 Mac 上完成以下设置，只需一次：

1. 在仓库的 **Settings** › **Environments** 中创建 `release-macos`，将您设为必需的审阅者，并将 `prod` 设为唯一的部署分支。
2. 在“钥匙串访问”中将证书连同私钥导出为带密码的 `.p12` 文件。保存文件和密码，然后删除该文件：

   ```bash
   base64 -i developer-id.p12 | gh secret set MACOS_CERTIFICATE_P12 --env release-macos --repo logicplanes/kaeso
   gh secret set MACOS_CERTIFICATE_PASSWORD --env release-macos --repo logicplanes/kaeso
   rm developer-id.p12
   ```

3. 在 App Store Connect 的**用户和访问** › **集成**中，创建一个具有**开发者**角色的团队 API 密钥。保存下载的 `.p8` 文件、它的密钥 ID，以及密钥列表上方的 Issuer ID：

   ```bash
   base64 -i AuthKey_ABC123DEF4.p8 | gh secret set APPLE_API_KEY_P8 --env release-macos --repo logicplanes/kaeso
   gh secret set APPLE_API_KEY_ID --env release-macos --repo logicplanes/kaeso --body ABC123DEF4
   gh secret set APPLE_API_ISSUER_ID --env release-macos --repo logicplanes/kaeso
   ```

4. 从 [Sparkle 的发布页](https://github.com/sparkle-project/Sparkle/releases)下载 `apps/desktop/project.yml` 中 `exactVersion` 指定的 Sparkle 版本并解压。在其文件夹中生成更新用的密钥对。`generate_keys` 会把私钥保存在您的登录钥匙串中，并打印公钥：

   ```bash
   ./bin/generate_keys --account kaeso
   ```

5. 将私钥存为机密，将公钥存为仓库变量；此后构建的每个应用都信任这个公钥：

   ```bash
   ./bin/generate_keys --account kaeso -x sparkle-private-key
   gh secret set SPARKLE_PRIVATE_KEY --env release-macos --repo logicplanes/kaeso < sparkle-private-key
   rm sparkle-private-key
   ./bin/generate_keys --account kaeso -p | gh variable set KAESO_SPARKLE_PUBLIC_KEY --repo logicplanes/kaeso
   ```

> [!IMPORTANT]
> 请备份钥匙串中的私钥。已安装的应用只接受用它签名的更新：一旦丢失，每份应用都会停留在当前版本，直到用户重新下载应用。

如果签名无法用 `KAESO_SPARKLE_PUBLIC_KEY` 验证，`appcast.sh` 不会写出 `appcast.xml`。因此，不匹配的密钥对会让任务停止，而不会影响已安装的应用。

### 检查版本的磁盘映像

下载磁盘映像，然后检查 Gatekeeper 是否接受它、公证票据是否已附加，以及它是否由本工作流构建：

```bash
gh release download v0.2.0 --repo logicplanes/kaeso --pattern 'Kaeso-*.dmg'
spctl -a -vv -t open --context context:primary-signature Kaeso-0.2.0.dmg
xcrun stapler validate Kaeso-0.2.0.dmg
gh attestation verify Kaeso-0.2.0.dmg --repo logicplanes/kaeso
```

`spctl` 会回答 `accepted` 和 `source=Notarized Developer ID`。打开磁盘映像，用同样的方式检查其中的应用：

```bash
spctl -a -vv /Volumes/Kaeso/Kaeso.app
xcrun stapler validate /Volumes/Kaeso/Kaeso.app
```

不带任何设置运行 `apps/desktop/scripts/package.sh`，会在您的 Mac 上构建同样的磁盘映像，采用临时签名且不经公证。它从检出的代码构建 `kaeso` 命令，且只适用于这台 Mac 的处理器；`KAESO_CLI` 可指定一个存有某个版本归档的文件夹来代替。`--help` 会列出它的设置。

## Windows 和 Linux 版应用

Release 工作流的 **App for Linux** 和 **App for Windows** 作业从标签构建 [Windows 和 Linux 版 Kaeso 应用](../console/desktop-app-windows-linux.md)：在 Ubuntu 22.04 上为 x86_64 和 aarch64 各构建一个 deb、一个 rpm 和一个 AppImage，在 Windows 上为 x86_64 构建安装程序。每个软件包命名为 `Kaeso-X.Y.Z-<系统>-<架构>`，例如 `Kaeso-X.Y.Z-linux-x86_64.deb` 或 `Kaeso-X.Y.Z-windows-x86_64-setup.exe`，旁边有同名并以 `.sig` 结尾的签名文件。

每个软件包都带有同一版本的 [`kaeso` 命令](#kaeso-命令)，应用用它在电脑上安装和启动 Kaeso。因此这些作业会等待 **CLI** 作业完成，用 `kaeso-checksums.txt` 核对其构建的归档，再将其中的命令放入软件包（`scripts/desktop-command.mjs`）：Linux 上使用静态构建，这样从 AppImage 中也能运行。

**Attest the app for Windows and Linux** 记录每个软件包的构建来源。对于稳定版本，**GitHub release** 写出 `desktop-update.json`，其中列出版本，以及每种系统、架构和软件包类型的地址和签名，并附上发布说明，应用会在询问是否安装之前显示这些说明（`scripts/desktop-update.mjs`）。它把软件包、签名和该文件放到发布页上。

已安装的应用从最新版本读取 `desktop-update.json`，而预发布版本永远不是最新版本。预发布版本只有软件包，没有该文件，因此不会有应用把它当作更新。不含应用的稳定版本会保留上一个版本的 `desktop-update.json`。

这些作业在 `release-desktop` 环境中运行。只要缺少下文的机密或变量，它们就只在摘要中列出缺少的名称，发布时不含应用。Windows 安装程序没有代码签名证书，因此打开它时 SmartScreen 可能会发出警告。

AppImage 包含采用 LGPL 的 GTK 和 WebKitGTK（见[许可证](contributing.md#windows-和-linux-版应用)）。

### 设置应用的更新

只需做一次：

1. 在仓库的 **Settings** › **Environments** 下创建 `release-desktop`，把您自己设为必需的审核者，把 `prod` 设为唯一的部署分支。
2. 生成带密码的更新密钥对。该命令把私钥写入 `kaeso-desktop.key`，把公钥写入 `kaeso-desktop.key.pub`：

   ```bash
   pnpm --filter kaeso-desktop app signer generate --write-keys kaeso-desktop.key
   ```

3. 把私钥及其密码存为机密，把公钥存为仓库变量，此后构建的每个应用都信任它。然后把私钥从这台电脑上移走：

   ```bash
   gh secret set TAURI_SIGNING_PRIVATE_KEY --env release-desktop --repo logicplanes/kaeso < kaeso-desktop.key
   gh secret set TAURI_SIGNING_PRIVATE_KEY_PASSWORD --env release-desktop --repo logicplanes/kaeso
   gh variable set KAESO_UPDATER_PUBLIC_KEY --repo logicplanes/kaeso < kaeso-desktop.key.pub
   ```

> [!IMPORTANT]
> 请备份私钥及其密码。已安装的应用只接受用它签名的更新：没有它，每份副本都会停留在当前版本，直到人们重新下载应用。

### 检查某个版本的软件包

下载一个软件包，并检查它确实由此工作流构建：

```bash
gh release download v0.2.0 --repo logicplanes/kaeso --pattern 'Kaeso-*-linux-x86_64.deb'
gh attestation verify Kaeso-0.2.0-linux-x86_64.deb --repo logicplanes/kaeso
```

`pnpm --filter kaeso-desktop app build` 会在您的电脑上构建同样的软件包，但不带更新密钥，因此它们永远不会自行更新。

## kaeso 命令

Release 工作流的 **CLI** 作业从标签为八个目标构建 [`kaeso` 命令](../cli/install.md)，每个目标都在对应系统和处理器的运行器上构建：macOS 和 Windows 的 `aarch64` 与 `x86_64`，以及 Linux 的这两种架构，分别是在 Ubuntu 22.04 上使用 glibc 的构建和静态 musl 构建。每个作业打包 `kaeso-X.Y.Z-<目标>.tar.gz`（Windows 为 `.zip`），其中有命令、补全脚本、手册页和许可证（`scripts/cli-release.mjs`）。静态构建还会生成 `kaeso-cli-X.Y.Z-linux-<架构>.deb` 和 `.rpm`。

作业在上传压缩包之前，会用安装程序安装它，并用 `kaeso upgrade` 升级它，两者都使用运行器上的一份发布版本副本。对于改动该命令的拉取请求，CI 运行同样的作业，因此发布从来不是某个目标的首次构建。CI 为每个系统构建一个压缩包；当改动涉及依赖、构建或打包时，以及在 `dev` 上的每次运行中，还会构建其他处理器的压缩包，因为只有这些部分会因处理器而异。面向搭载 Apple 处理器的 Mac 的压缩包在那里只进行编译，由 `dev` 上的 **Arm Macs** 工作流在这样的 Mac 上构建并运行。

一次发布会两次等待搭载 Apple 处理器的 Mac：在 **Checks** 中，为这个压缩包和 [Mac 版应用](#mac-版应用)的测试；在 **Tag** 之后，为要发布的压缩包和应用。在 **Tag** 之前，尚未发布任何内容。在那之后，镜像、npm 包和 crate 已经发布，但 GitHub 发布页仍在等待，因此不会向任何安装提供新版本。[Unstarted jobs](testing.md#持续集成) 会重新启动没有得到机器的作业。

随后 **kaeso downloads** 写入 `kaeso-checksums.txt`，即每个压缩包和软件包的 SHA-256，并将安装程序添加为 `install-cli.sh` 和 `install-cli.ps1`。**Attest the CLI** 记录它们的构建来源。**GitHub release** 像对待 `release.json` 一样为 `kaeso-checksums.txt` 签名（[为版本签名](#为版本签名)），并把所有文件放到发布版本上。安装程序和 `kaeso upgrade` 从最新版本读取 `kaeso-checksums.txt`，而预发布版本永远不是最新版本。

### 发布软件包清单

发布版本带有 `kaeso-cli-X.Y.Z-package-manifests.tar.gz`：一个 Homebrew formula、一个 Scoop 清单和 `Logicplanes.KaesoCLI` 的 winget 清单，由 `crates/kaeso-cli/packaging` 中的模板填入该版本的地址和校验和生成。工作流不会发布其中任何一个。要通过包管理器提供某个版本，请下载该压缩包，并把其中的文件放到该管理器读取的位置：

```bash
gh release download v0.2.0 --repo logicplanes/kaeso --pattern 'kaeso-cli-*-package-manifests.tar.gz'
tar -xzf kaeso-cli-0.2.0-package-manifests.tar.gz
```

- `homebrew/kaeso.rb` 放入 tap 的 `Formula` 文件夹。
- `scoop/kaeso.json` 放入 bucket 的 `bucket` 文件夹。
- `winget` 中的文件放入提交给 `microsoft/winget-pkgs` 的拉取请求的 `manifests/l/Logicplanes/KaesoCLI/0.2.0`。

对于由它们之一安装的命令，`kaeso upgrade` 不会改动，并会给出该管理器自己的更新方式。

### 检查某个版本的命令

下载一个压缩包，并检查它确实由此工作流构建：

```bash
gh release download v0.2.0 --repo logicplanes/kaeso --pattern 'kaeso-0.2.0-x86_64-unknown-linux-gnu.tar.gz'
gh attestation verify kaeso-0.2.0-x86_64-unknown-linux-gnu.tar.gz --repo logicplanes/kaeso
```

## 制作预发布版本

在 `prod` 上用 `0.2.0-rc.1` 这样的版本号运行 Release 工作流。预发布版本在 npm 上使用 `next` 标签，镜像只使用其版本号作为标签，GitHub 也从不把它标记为最新版本。之后是否部署网站可自行决定。

## 制作热修复

热修复只修复最新版本，不包含 `dev` 上此后积累的内容。只要 `prod` 没有越过该版本的标签，就可以这样做。

1. 从该版本的标签创建分支：

   ```bash
   git fetch origin --tags
   git switch -c hotfix/0.2.1 v0.2.0
   ```

2. 用一个能重现缺陷的测试修复它，并在 `CHANGELOG.md` 的 `[Unreleased]` 下添加一行。这一行就是热修复的变更日志。
3. 把分支推送到 `prod`：

   ```bash
   git push origin hotfix/0.2.1:prod
   ```

4. 在 `prod` 上用热修复的版本号运行 Release 工作流。
5. 像[制作一个版本](#制作一个版本)中那样把热修复合并回 `dev`。如果 `CHANGELOG.md` 冲突，保留 `dev` 在 `[Unreleased]` 下的内容，并把热修复的分节放在其下方。

## 撤回版本

如果启动发布后发现问题，请停止运行：取消它，或拒绝正在等待的作业。实例、各个应用和安装程序只从 GitHub release 得知一个版本，而它是一次运行最后发布的内容，所以在此之前停止的版本不会到达其中任何一个。已经公开的内容会保留，因为可能有人已经在用：绝不要删除或移动标签，也绝不要替换镜像或软件包。

| 停止的时间 | 已经公开的内容 | 下一个版本号 |
| --- | --- | --- |
| **Tag** 运行之前 | 无 | 不变 |
| **Tag** 之后 | 标签，以及 `prod` 和 `claude-plugin` 上的发布提交 | 下一个 |
| 镜像、软件包或模板之后 | 还包括它们，并且 `latest` 指向它们：镜像（连同 `MAJOR.MINOR`）、npm，以及 Launch on AWS 按钮打开的模板 | 下一个 |
| **GitHub release** 之后 | 全部内容，而且实例可能已在运行它。不要撤回，请[制作热修复](#制作热修复) | 下一个 |

**Tag** 之后：

1. 按照[制作一个版本](#制作一个版本)的第 5 步把标签合并到 `dev`。否则下一个版本会在 **Validate** 中停止。
2. 在 `dev` 上修复问题，并尽快制作下一个版本，因为只有它会移动所有的 `latest`。如果需要超过一天，请把镜像和 npm 指回最后发布的版本，例如 0.2.0：

   ```bash
   for image in gateway console updater; do
     docker buildx imagetools create -t "ghcr.io/logicplanes/kaeso-$image:latest" "ghcr.io/logicplanes/kaeso-$image:0.2.0"
   done
   npm dist-tag add @logicplanes/kaeso-tokens@0.2.0 latest
   npm dist-tag add @logicplanes/kaeso-ui@0.2.0 latest
   ```

3. 如果问题在软件包本身，请提醒已经安装它的人：npm 上使用 `npm deprecate`，crates.io 上使用 `cargo yank`。

其余的由下一个版本完成：它的说明包含自最后发布的版本以来的所有内容，被撤回版本带来的手动步骤也仍然有效。如果要公开说明某个版本已撤回，请为它的标签创建一个标记为预发布的 GitHub release，写一句原因，不附带文件。它仍然算作已撤回。

## 部署网站

docs.kaeso.app 上的文档和 ui.kaeso.app 上的展示站点都是静态网站，从版本的标签构建：

```bash
git fetch origin --tags
git checkout v0.2.0
pnpm install --frozen-lockfile && pnpm build:packages
pnpm --filter kaeso-docs build
pnpm --filter kaeso-showcase build
```

文档的构建会从 GitHub API 读取 logicplanes/kaeso 的星标数，显示在侧边栏中。请设置 `GITHUB_TOKEN`，这样就不受 GitHub 每小时 60 次请求的限制；没有得到响应时，网站不显示数字。

把 `apps/docs/dist` 和 `apps/showcase/dist` 原样上传。它们包含每种语言的每个页面、`robots.txt`、`sitemap.xml`，以及每种语言一个 `404.html`。托管服务需要用 `console.html` 响应 `/console`，并用对应语言的 `404.html` 响应未知地址。

### 内容安全策略

每次构建都会把网站的策略作为 `<meta>` 标签写入每个页面，也写入 `csp.txt` 和 `_headers`。还要把它作为 `Content-Security-Policy` 响应头发送，因为只有响应头才能加上 `frame-ancestors 'none'`。文档的响应头始终不变：

```text
default-src 'self'; script-src 'self'; style-src 'self'; img-src 'self' data:; font-src 'self'; connect-src 'self'; object-src 'none'; base-uri 'self'; form-action 'self'; frame-ancestors 'none'
```

展示站点的策略为它的每个内联脚本和样式列出一个哈希值，这些哈希会随它们变化。从要部署的那次构建的 `csp.txt` 中获取它的响应头。

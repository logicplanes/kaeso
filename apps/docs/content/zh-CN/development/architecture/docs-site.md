---
title: 文档站点
description: 构建如何把 Markdown 页面变成 docs.kaeso.app，供修改 apps/docs 时参考。
order: 3
---

文档是 `apps/docs` 中的 `kaeso-docs` 包：Markdown 页面在构建时编译成一个静态站点，只用 `@logicplanes/kaeso-ui` 绘制。[编写文档](../documentation.md)介绍页面本身；本页介绍把页面变成站点的代码。

```mermaid
flowchart TD
  accTitle: 从 Markdown 到站点
  accDescr: 构建时，scripts/content 读取 content 中的页面和 diagrams 中已绘制的图示，进行检查，并为每种语言的站点、每个页面和搜索写出虚拟模块。src 中的 React 应用用 UI 库绘制它们，Vite 写出 dist。
  subgraph build [构建时，在 Vite 中]
    pages[content/<br>页面] --> compiler
    diagrams[diagrams/<br>已绘制的图示] --> compiler
    compiler[scripts/content<br>检查 frontmatter、链接、<br>锚点和图片]:::accent --> modules[虚拟模块<br>每种语言的站点、<br>页面和搜索]
  end
  modules --> app[src/<br>React 和 kaeso-ui] --> dist[dist/<br>静态站点]
```

## 构建

`apps/docs/scripts/content` 把页面转换为站点的模块：

| 文件                                      | 职责                                                                                                                                                                                                   |
| ----------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| `frontmatter.ts`                          | frontmatter 的四个字段，每种错误都有对应的提示                                                                                                                                                         |
| `slug.ts`                                 | GitHub 的标题锚点，以及由文件名生成的地址                                                                                                                                                              |
| `compile.ts`                              | 单个页面：先用关闭了原始 HTML 的 marked 词法分析器，再转为 `src/markdown/ast.ts` 中的页面格式，同时检查链接、把带 `tab` 的连续代码块合成代码组、把页面链接列表做成链接卡片，并为搜索收集每个小节的文本 |
| `site.ts`                                 | 单种语言：地址、侧边栏、按阅读顺序排列的页面、按 GitHub 方式解析的相对链接、图片及其尺寸                                                                                                               |
| `docs.ts`                                 | 所有语言，并检查各语言包含相同的页面、顺序也相同                                                                                                                                                       |
| `diagram.ts`、`mermaid.ts`、`diagrams.ts` | 图示：基于 Kaeso 令牌的 Mermaid 配置、在无头 Chromium 中的绘制，以及 `pnpm --filter kaeso-docs diagrams`                                                                                               |
| `agents.ts`                               | 页面的 Markdown 版本（链接指向其他页面的 Markdown），以及 `llms.txt`                                                                                                                                   |
| `plugin.ts`                               | Vite 插件：虚拟模块、开发时的重新加载、每个页面每种语言一个 HTML 文件、`404.html` 文件和站点地图                                                                                                       |
| `prerender.ts`                            | 把 `src/entry-server.tsx` 渲染的每个页面写入其 HTML 文件，并把库的内联样式写入一个样式表                                                                                                               |
| `github.ts`                               | 从 GitHub API 读取 logicplanes/kaeso 的星标数，每次构建读取一次，设置了 `GITHUB_TOKEN` 时使用它；侧边栏从 100 起在**在 GitHub 上加星标**旁显示该数字，无法访问 GitHub 的构建不显示数字                 |
| `check.ts`                                | `pnpm --filter kaeso-docs check:content`：不构建应用、执行相同的检查                                                                                                                                   |

开发时，问题会被打印出来，页面照常渲染。构建和 `check:content` 遇到问题则会失败，并指出文件。

## 安全

任何人都可以在 GitHub 上用浏览器提议修改页面，因此构建把页面当作不可信的文本：

- marked 只做词法分析，并关闭 HTML 词法分析器，所以 `<script>`、`<img onerror>` 和其他任何标签都保持为字面文本。
- 链接引用已关闭，链接只保留 http、https 和 mailto。协议在去除空白和控制字符之后检查，所以 `java\nscript:` 也会被发现。
- 图片只能来自 `content/`。
- React 在构建时和浏览器中都从普通对象绘制页面，没有任何代码设置 `innerHTML`。

`scripts/content/compile.test.ts` 收录了这些用例。

## 图示

`mermaid` 块在构建时变成两个静态 SVG 文件，所以没有 Mermaid 代码进入浏览器，严格的内容安全策略也保持不变。`mermaid.ts` 在 Chromium 中用 `@logicplanes/kaeso-tokens` 的颜色、字体和圆角绘制每个图示，浅色和深色各一次。随后它把每个计算出的样式写到对应元素上，并去掉样式表，这样通过 `<img>` 显示的 SVG 不依赖页面的任何东西。

绘制结果提交在 `apps/docs/diagrams/` 中，以图示源码、Mermaid 版本和配置的哈希命名。没有 Chromium 的构建只读取它们。页面用 `ThemeImage` 同时放入两张图，只显示与当前主题对应的那张。

## 表格和条目

`src/markdown/render.tsx` 决定表格的呈现方式，因此作者只需编写普通的 Markdown 表格：

- 三列或更多列、且行中含有段落文字的表格，在任何宽度下都显示为条目列表。段落文字指第一列之后的某一列平均超过约 40 个字符，或有单元格超过 90 个字符；一个汉字按两个字符计算。
- 在条目中，第一个单元格是名称，只含代码时以等宽字体显示。大多较短的列作为要点显示在名称旁边，其余内容作为说明显示在下方。
- 其他三列或更多列的表格在 640 像素及以上宽度仍显示为表格，在手机上显示为同样的条目。
- 只由一个代码片段组成的 `####` 标题开始一个参数条目，显示方式相同。紧随其后、含有 `·` 的段落是它的要点行，条目一直延续到下一个标题。

## 加载

`src/router.tsx` 为每种语言提供一棵路由树。它的布局加载该语言的站点模块，其中包含侧边栏以及每个页面的地址和标题，因此侧边栏与框架一起绘制，从不跳动。页面的描述和文件放在它自己的代码块中，**本页内容**由它的标题生成，因为只有打开的页面才会显示它们。该模块按阅读顺序列出页面，所以页面的上一页和下一页就是它在其中的相邻页面。每个地址加载其页面自己的代码块。

- 悬停或聚焦链接时会加载页面的代码块（`defaultPreload: "intent"`），所以页面能立即打开。
- 搜索的代码在首次绘制后稍晚加载。它的索引，即每个小节的开头文本，在有人指向或聚焦搜索按钮、或打开搜索时加载。在它加载完成之前输入的内容会成为它的查询。
- 搜索首先按输入的原词查找：先是标题或描述匹配的页面，再是标题匹配的章节，最后是正文匹配的章节，并显示其中一行文字，标出匹配的词。用其他说法表达同一内容的页面（`src/shell/search-words.ts`）列在其后的**相关内容**下；如果没有页面包含输入的原词，则由它们顶替。每一组中，指南都排在“开发”下的页面之前。复数形式也能找到单数形式；没有结果时，搜索允许较长的词中有一处拼写错误。
- 每个页面的 HTML 都会预加载其语言和页面本身的代码块。
- `vite.config.ts` 把来自 `@logicplanes/kaeso-ui` 的导入改写为库中各组件的入口（`uiEntryImports`），与控制台相同。
- 站点只获取自己的代码块，由路由器的加载器保存，所以不需要 TanStack Query。

打开英文地址时，`head.js` 会按已记住的语言（否则按浏览器的语言偏好）打开 `/de` 或 `/zh-CN` 下的页面，英文页面不会先绘制出来。在菜单或搜索中选择的语言会保存为 `kaeso-docs:locale`。读者在代码组中选择的标签页会保存为 `kaeso-docs:code-tab`，此后每个页面上带有同名标签页的代码组都会默认打开它。

## 导航

侧边栏会展开当前页面所在的分组，其他分组保持读者离开时的状态，初始为收起。页面的子页面折叠在它下面，旁边有一个箭头，除非您正在该页面或其子页面上。在侧边栏中选择页面时，侧边栏不会移动：离开的分组保持展开，直到您从别处进入某个页面，该页面随后会显示在可见范围内。返回时会回到之前阅读的位置（`src/places.ts`）。**本页内容**在 1280 像素及以上宽度时显示在正文旁边，比窗口高时会自行滚动；更窄时，它折叠在页面说明下方。

## 渲染好的页面

构建会把每个页面渲染进它的 HTML，因此读者、搜索引擎和链接预览无需运行脚本就能拿到页面的文字、标题、链接和表格。`vite build` 会构建两次应用：一次为浏览器，一次为 Node 构建 `src/entry-server.tsx`。`prerender.ts` 用内存历史记录和 React 的 `prerender` 渲染每个页面（包括三个“未找到”页面），并写入该页面的 HTML 文件。

- 浏览器用 `hydrateRoot` 接管这些标记，因此它的首次渲染必须与之一致。从 `localStorage` 或窗口读取的内容（例如代码组的标签页或侧边栏的分组）先使用默认值，之后再改变；收起了侧边栏或选择了其他标签页的读者会看到它切换一次。`head.js` 会在首次绘制前设置主题，并在侧边栏和页面首次出现的那一帧将它们滚动到相应位置。
- 内容安全策略不允许 style 属性，而库会设置一些，例如侧边栏的宽度。构建会把每个 style 属性移到 `data-prerender-style` 属性中，由生成的样式表匹配；浏览器在水合之前再把它们变回内联样式。
- “未找到”页面会响应每个未知地址，因此浏览器会重新绘制它。代码无法加载的页面（例如缓存的旧版本页面）会保持构建写出的样子。
- 每个页面的头部都包含 JSON-LD：语言首页是 `WebSite`，其他每个页面是 `TechArticle` 和 `BreadcrumbList`。

## 构建产物

`pnpm --filter kaeso-docs build` 写出 `apps/docs/dist`：每种语言的每个页面一个 HTML 文件，其中包含渲染好的页面，以及供搜索引擎和链接预览使用的头部。每个页面还会以 Markdown 写在其地址加 `.md` 处，每种语言一个 `llms.txt` 为编程智能体和 AI 搜索列出这些文件。每个页面说明下方的**复制页面**会复制该文件；它的菜单可以打开该文件，或请 ChatGPT 或 Claude 阅读它。旁边还有每种语言一个 `404.html`、`sitemap.xml`、`robots.txt`，以及写在 `csp.txt` 和 `_headers` 中的站点[内容安全策略](../releasing.md#内容安全策略)。

构建以两项检查结束。`scripts/budget.ts` 根据打包预算检查框架和每个页面，`scripts/check-site.mjs` 检查站点地图（每个页面都要有 `<lastmod>`）和每个页面的头部。随后 `pnpm --filter kaeso-docs licenses:check` 检查构建中每个包的许可证。

### 日期

`apps/docs/lastmod.json` 为每个页面记录其 Markdown 的哈希值，以及带来这份文本的发布的日期。生产构建从没有历史记录的发布标签运行，无法询问 git。

- 只有发布会写入这个文件。站点只会随发布上线，因此 Release 工作流的 **Prepare** 作业会把发布当天的日期写给自上次发布以来 Markdown 有改动的每个页面，无论是哪些拉取请求改动了它。预发布版本不标注任何日期。
- 拉取请求从不修改这个文件，因此两个修改页面的拉取请求不会在其中产生冲突。
- 站点地图中的 `<lastmod>` 和 `TechArticle` 的 `dateModified` 都是这个日期。两次发布之间的构建会把构建当天的日期给自上次发布以来有改动的页面。
- 页面的 Markdown 中写的是 `\{{version}}` 而不是版本号，因此仅仅发布不会改变任何页面的日期。
- 夹具页面在 `e2e/fixtures/` 中有自己的文件，没有任何命令会写入它：您修改过的夹具页面会得到构建当天的日期。
- 展示站点的 `apps/showcase/lastmod.json` 工作方式相同，记录的是每个已构建页面文本的哈希值。

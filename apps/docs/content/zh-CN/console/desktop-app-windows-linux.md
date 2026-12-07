---
title: Windows 和 Linux 版 Kaeso 应用
nav: Windows 和 Linux 版应用
description: 在 Windows 或 Linux 的独立窗口中使用控制台，在多个 Kaeso 实例之间切换，并通过浏览器登录。
order: 27
---

Windows 和 Linux 版 Kaeso 应用在原生窗口中显示您使用的每个实例的控制台，并采用系统自己的菜单和键盘快捷键。只需添加一次实例，之后按 Ctrl+Shift+O 即可在它们之间切换。在 Mac 上，请使用 [Mac 版 Kaeso 应用](desktop-app.md)。

## 准备工作

- 一台运行 Windows 10 或更高版本、采用 64 位 Intel 或 AMD 处理器的电脑，或一个带有 GTK 3 和 WebKitGTK 4.1 的 Linux 桌面，例如 x86_64 或 aarch64 上的 Ubuntu 22.04、Debian 12、Fedora 38 或更高版本。
- 一个 Kaeso 实例的地址，例如 `kaeso.example.com`。没有实例时，可以试用演示。

## 安装应用

从 GitHub 上 [Kaeso 最新版本](https://github.com/logicplanes/kaeso/releases/latest)的附件中下载适合您系统的软件包。用于 ARM 电脑的 Linux 软件包以 `aarch64` 而不是 `x86_64` 结尾。

| 系统 | 软件包 | 安装方法 |
| --- | --- | --- |
| Windows | `Kaeso-{{version}}-windows-x86_64-setup.exe` | 打开安装程序。它为您的账户安装 Kaeso，不需要管理员权限。 |
| Debian、Ubuntu | `Kaeso-{{version}}-linux-x86_64.deb` | `sudo apt install ./Kaeso-{{version}}-linux-x86_64.deb` |
| Fedora、openSUSE | `Kaeso-{{version}}-linux-x86_64.rpm` | `sudo dnf install ./Kaeso-{{version}}-linux-x86_64.rpm` |
| 其他 Linux | `Kaeso-{{version}}-linux-x86_64.AppImage` | 运行 `chmod +x Kaeso-{{version}}-linux-x86_64.AppImage`，然后打开该文件。 |

从“开始”菜单或桌面的应用列表中打开 **Kaeso**。应用打开后显示实例选择器。

在 Windows 上，应用用 Microsoft Edge WebView2 显示页面，Windows 11 自带它；在 Windows 10 上，缺少它时安装程序会下载。在 Linux 上，deb 和 rpm 软件包使用发行版的 GTK 和 WebKitGTK，AppImage 则自带副本（见[许可证](../development/contributing.md#windows-和-linux-版应用)）。

> [!NOTE]
> Windows 安装程序没有用代码签名证书签名，因此 Microsoft Defender SmartScreen 可能会在运行前发出警告。选择**更多信息**，再选择**仍要运行**，或者先[检查该文件确实由 Kaeso 的 Release 工作流构建](../development/releasing.md#检查某个版本的软件包)。

### 自行构建应用

如果要修改应用，请改为从 Kaeso 的仓库构建。您需要 Node.js 24、pnpm 和 Rust（见[本地环境](../development/local-setup.md)）。在 Windows 上，还要安装 Microsoft C++ 生成工具。在 Debian 或 Ubuntu 上，安装 GTK、WebKitGTK 和打包工具：

```bash
sudo apt-get install libgtk-3-dev libwebkit2gtk-4.1-dev librsvg2-dev libxdo-dev patchelf rpm
```

获取此版本的代码，然后构建软件包：

```bash
git clone --depth 1 --branch v{{version}} \
  https://github.com/logicplanes/kaeso.git
cd kaeso
pnpm install
pnpm --filter kaeso-desktop app build
```

软件包位于 `apps/desktop-windows-linux/src-tauri/target/release/bundle`。自行构建的应用从不检查更新，因此每个新版本都要用同样的方式构建。

## 添加实例

应用中的每个实例对应一个 Kaeso 部署。

1. 按 Ctrl+Shift+O 打开选择器。首次启动时，应用会自动打开它。
2. 输入实例的地址，例如 `kaeso.example.com`，然后按回车键。
3. 应用会检查该地址上是否有 Kaeso 响应，然后添加实例并打开其登录页面。

不带 `https://` 或 `http://` 的地址使用 HTTPS。本机或局域网上的地址，例如 `localhost`、`kaeso.local` 或 `192.168.1.20`，除非您输入 `https://`，否则使用 HTTP。应用会按地址为实例命名。

在添加第一个实例之前，选择器底部的**打开演示**会添加 Kaeso 的只读演示。

## 在实例之间切换

按 Ctrl+Shift+O，或在控制台侧边栏底部的账户菜单中选择**切换**。输入内容可按名称或地址筛选，用方向键选择实例，然后按回车键。按 Esc 键可回到之前所在的实例，列表会将其标为**当前**。

您也可以从**实例**菜单打开实例，或用 Ctrl+1 到 Ctrl+9 打开前九个实例。应用启动时会打开您上次使用的实例。

选择器中的每个实例都有一个 **…** 按钮，其菜单包含**重命名…**、**上移**和**下移**、**在浏览器中打开**、**复制地址**和**移除…**。名称只在应用中显示。

关闭窗口会退出应用。

## 登录

应用通过您的默认浏览器为您登录，单点登录、通行密钥和密码管理器在浏览器中照常可用。

1. 在应用中实例的登录页面上，选择**在浏览器中继续**。
2. 如果尚未在浏览器中登录，请在浏览器中登录。
3. 浏览器会显示您的姓名和邮箱地址，并询问“以 … 的身份打开 Kaeso 应用？”。选择**打开 Kaeso**；如果浏览器询问是否打开链接，请允许。

应用会回到前台，显示已登录的控制台。应用、浏览器和实例之间的步骤与 Mac 版应用相同（见[登录](desktop-app.md#登录)）：一个 60 秒内有效的一次性代码，并且必须配合一个从不离开应用的密钥。

应用的会话是独立的：它显示在**账户** › **会话**中，在浏览器中退出登录不会让应用退出登录。在支持浏览器登录的实例上，单点登录从不在应用内进行。页面要前往身份提供商时，应用会改为启动浏览器登录。

在执行敏感操作（例如轮换密钥）之前，控制台会请您确认是您本人。选择**在浏览器中继续**，再选择**确认**；应用会继续您刚才的操作。

较旧的实例不显示**在浏览器中继续**。请在应用中的页面上用密码或单点登录登录。

## 在应用中使用控制台

- **其他网站。** 指向其他网站的链接会在默认浏览器中打开。控制台自己打开的窗口，例如服务商的登录窗口，会作为应用的小窗口打开。
- **下载**的文件会保存到“下载”文件夹。文件名已存在时会加上编号，例如 `usage (1).csv`。
- **缩放**使用 Ctrl+=、Ctrl+- 和 Ctrl+0。每个实例都会记住自己的缩放比例。
- 按 Ctrl+P **打印**页面。
- **在浏览器中打开**会在默认浏览器中打开当前页面，**复制地址**会复制其地址。两者都在**实例**菜单中。
- **文件**菜单中的**设置…** 会打开**账户** › **外观**。窗口跟随控制台的**主题**，选择**系统**时跟随您的桌面。Mac 版应用的侧边栏选项在这里不存在。

应用跟随系统语言，以英语、德语或简体中文显示。

## 应用如何更新

应用在启动时检查新版本，之后每天检查一次，并在后台下载。随后它会询问您：**重新启动并更新**会安装该版本并再次打开同一实例，**稍后**则在第二天再次询问。**帮助** › **检查更新…** 会立即检查。

在 Windows 上以及使用 AppImage 时，更新不需要密码。deb 或 rpm 软件包通过系统的软件包管理器安装，它会要求输入管理员密码。

应用只接受来自 Kaeso 在 GitHub 上的稳定版本、且带有 Kaeso 签名的更新，从不安装预发布版本。

## 键盘快捷键

控制台自己的快捷键，例如 Ctrl+K，在应用中同样可用（见[熟悉控制台](index.md#熟悉控制台)）。在 Windows 上，按 Alt 和菜单名中带下划线的字母可打开该菜单。在 Windows 上，加号和减号在您的键盘布局中的位置即为缩放键：在法语键盘上，按 Ctrl 和输入减号的键可缩小，按 Ctrl+Shift+6 可打开第六个实例。如果某个键在您的布局中与 AltGr 一起输入字母，例如波兰语键盘上的 O，则它会输入该字母，不会触发快捷键。

### 实例

| 快捷键 | 作用 |
| --- | --- |
| Ctrl+Shift+O | 切换实例 |
| Ctrl+1 到 Ctrl+9 | 打开前九个实例之一 |
| Ctrl+Shift+N | 添加实例 |
| Ctrl+Alt+O | 在浏览器中打开当前页面 |
| Ctrl+Shift+Alt+C | 复制当前页面的地址 |

### 页面

| 快捷键 | 作用 |
| --- | --- |
| Alt+← 和 Alt+→ | 后退和前进 |
| Ctrl+R | 重新加载页面 |
| Ctrl+=、Ctrl+- 和 Ctrl+0 | 放大、缩小和实际大小 |
| Ctrl+P | 打印页面 |

### 窗口

| 快捷键 | 作用 |
| --- | --- |
| Ctrl+Alt+S | 显示或隐藏侧边栏 |
| Ctrl+, | 打开外观设置 |
| F11 | 进入或退出全屏 |
| Linux 上为 Ctrl+Q，Windows 上为 Alt+F4 | 退出应用 |
| F1 | 打开本页面 |

### 实例选择器

| 快捷键 | 作用 |
| --- | --- |
| ↑ 和 ↓ | 选择实例 |
| 回车键 | 打开实例，或添加输入的地址 |
| Esc | 清除输入的内容，或关闭选择器 |

## 隐私

每个实例都有自己的 Cookie、存储和缓存，与其他实例和您的浏览器相互隔离。您可以同时登录多个实例，甚至以不同的身份登录。

移除实例会删除其 Cookie 和存储，应用也会忘记其地址。实例本身和您的账户不受影响。应用的会话会保留在**账户** › **会话**中直到过期；在那里结束会话即可立即让它退出登录（见[退出其他浏览器的登录](account.md#退出其他浏览器的登录)）。

应用只连接您添加的实例，以及用于检查更新的 GitHub。它把实例列表及其数据保存在您的用户配置中：Windows 上是 `%APPDATA%\app.kaeso.desktop`，Linux 上是 `~/.local/share/app.kaeso.desktop`。

## 解决问题

### “此地址上没有 Kaeso 实例响应。”

该地址上有服务响应，但不是 Kaeso，例如实例前面要求先登录的代理。

1. 在浏览器中打开该地址，检查它是否显示控制台的登录页面。
2. 如果是，在选择器中选择**仍然添加**。

### “无法访问此地址。”

域名无法解析、服务器未运行、VPN 未连接，或证书不受信任。在浏览器中打开该地址，修复它报告的问题，然后在选择器中再次按回车键。

### “互联网上的地址需要 https://。”

应用只通过 HTTPS 打开公网地址；纯 HTTP 只适用于本机和局域网。请通过 HTTPS 提供实例（见[域名和 TLS](../self-hosting/domains-and-tls.md)），或输入它在局域网中的地址。

### 浏览器没有回到应用

浏览器通过 `kaeso://` 链接把登录交给应用。在 Linux 上，AppImage 在首次运行时注册该链接，因此请从您保留的文件打开一次应用，之后不要移动该文件。如果浏览器询问是否打开链接，请允许。然后在应用中再次选择**在浏览器中继续**。

### “无法访问 kaeso.example.com”

实例没有响应，或这台电脑已离线。应用会持续重试，实例一响应就显示控制台。选择**重试**可立即重新加载，选择**在浏览器中打开**可查看浏览器报告的问题，选择**切换实例**可打开其他实例。

### “此构建不会自行更新。”

应用是您自行构建的，或者来自没有 Kaeso 更新密钥的构建。请从发布页面下载最新的软件包，并覆盖安装。

## 下一步

- [账户和语言](account.md)：保护账户安全，并选择主题和语言。
- [登录和单点登录](../self-hosting/sign-in.md)：了解登录页面提供的方式，以及如何重新进入。
- [安装](../self-hosting/installation.md)：在服务器上安装 Kaeso，供应用连接。

---
title: Kaeso app for Windows and Linux
nav: App for Windows and Linux
description: Run Kaeso on your Windows or Linux computer without a terminal, and use the console of every install in a window of its own.
order: 27
---

The Kaeso app for Windows and Linux shows the console of every install you use in a native window, with the menus and keyboard shortcuts of your system. Add your installs once, then switch between them with Ctrl+Shift+O. On a Mac, use the [Kaeso app for Mac](desktop-app.md).

## Before you begin

- A PC with Windows 10 or later on a 64-bit Intel or AMD processor, or a Linux desktop with GTK 3 and WebKitGTK 4.1, such as Ubuntu 22.04, Debian 12 or Fedora 38 or later, on x86_64 or aarch64.
- The address of a Kaeso install, such as `kaeso.example.com`. Without one, the app [sets one up on this computer](#run-kaeso-on-this-computer), or opens the demo.

## Install the app

Download the package for your system from the assets of [Kaeso's latest release](https://github.com/logicplanes/kaeso/releases/latest) on GitHub. Linux packages for ARM computers end in `aarch64` instead of `x86_64`.

| System | Package | Install it |
| --- | --- | --- |
| Windows | `Kaeso-{{version}}-windows-x86_64-setup.exe` | Open the installer. It installs Kaeso for your account, without administrator rights. |
| Debian, Ubuntu | `Kaeso-{{version}}-linux-x86_64.deb` | `sudo apt install ./Kaeso-{{version}}-linux-x86_64.deb` |
| Fedora, openSUSE | `Kaeso-{{version}}-linux-x86_64.rpm` | `sudo dnf install ./Kaeso-{{version}}-linux-x86_64.rpm` |
| Any other Linux | `Kaeso-{{version}}-linux-x86_64.AppImage` | `chmod +x Kaeso-{{version}}-linux-x86_64.AppImage`, then open the file. |

Open **Kaeso** from the Start menu or your desktop's app list. The app opens with the instance selector.

On Windows, the app shows pages with Microsoft Edge WebView2, which Windows 11 includes; on Windows 10 the installer downloads it when it is missing. On Linux, the deb and rpm packages use your distribution's GTK and WebKitGTK, and the AppImage carries its own copies ([licenses](../development/contributing.md#the-app-for-windows-and-linux)).

> [!NOTE]
> The Windows installer isn't signed with a code-signing certificate, so Microsoft Defender SmartScreen may warn before it runs. Choose **More info**, then **Run anyway**, or [check that Kaeso's Release workflow built the file](../development/releasing.md#check-a-releases-packages) first.

### Build the app yourself

To change the app, build it from Kaeso's repository instead. You need Node.js 24, pnpm and Rust ([local setup](../development/local-setup.md)). On Windows, also install the Microsoft C++ Build Tools. On Debian or Ubuntu, install GTK, WebKitGTK and the packaging tools:

```bash
sudo apt-get install libgtk-3-dev libwebkit2gtk-4.1-dev librsvg2-dev patchelf rpm
```

Get the code of this release, then build the packages:

```bash
git clone --depth 1 --branch v{{version}} \
  https://github.com/logicplanes/kaeso.git
cd kaeso
pnpm install
pnpm --filter kaeso-desktop app build
```

The packages are in `apps/desktop-windows-linux/src-tauri/target/release/bundle`. An app you built yourself never checks for updates, so build each new release the same way.

## Run Kaeso on this computer

Without an install of your own, the app sets one up on this computer. It runs in Docker, and its data stays on this computer. It needs 4 GB of memory and 5 GB of free disk for Docker.

1. Choose **Run Kaeso on this PC** on Windows or **Run Kaeso on this computer** on Linux. Later, **New Kaeso on this PC…** or **New Kaeso on this computer…** under the list of instances sets up another one.
2. Choose **Set up**. Name and port have good defaults; **Options** changes them.
3. Watch the steps, or do something else in the meantime. The app shows how much is downloaded, and its button on the taskbar or in the dock shows it too. A notification comes when Kaeso is ready and the app isn't in front.
4. Create your account on the page that opens.

**Docker** runs Kaeso and its databases. When it is missing, the app names the ways to get it, Docker Desktop on Windows and Docker Engine or Docker Desktop on Linux, and goes on by itself once it is there. When Docker is stopped, the app starts it. Docker Desktop may ask you to accept its terms or to restart the PC; answer it in its own window. On Linux, your system may ask for your password.

**Cancel** stops the set-up. What was downloaded stays, and **Set up** goes on from there. If you close the app meanwhile, it asks first. Stopping, restarting and deleting always run to their end, so the app may take a moment longer to close.

### Look after an install on this computer

The list of instances shows what each install does: **Running**, **Stopped** or **Running, update available**. Opening a stopped one starts it, and Docker with it. Its **…** menu, and the **Instance** menu while it is in front, have:

| Choose | To |
| --- | --- |
| **Stop**, **Start** and **Restart** | Take it down and bring it up again. Its data stays |
| **Update to X.Y.Z** | Install the newest release. **What's new in X.Y.Z** shows its notes. When a release asks for steps by hand, the app shows them before it changes anything |
| **Install updates automatically** | Let the app install updates by itself. It is off at first |
| **Reach servers on this computer** | Let its custom providers and MCP servers reach servers such as LM Studio or Ollama. It is off at first, and Kaeso restarts for it |
| **Show logs** | Read what each service logs, search it, copy it or save it |
| **Copy API address** | Copy the address your apps use, such as `http://localhost:8080/v1` |
| **Show in File Explorer** or **Show in Files** | Open the folder with the install's settings |
| **Delete…** | Delete the install with all of its data. The app asks you to type its name |

With **Install updates automatically** on, the app installs an update once it has been in the background for 10 minutes and nothing else is under way. Kaeso restarts for it, and requests running at that moment end; the app can't see whether another program sends some. Inside the app, the install's console has the same choice and **Update now** under **Settings** › **Instance** › **Updates**. On Linux with Docker Engine, an install has an [updater of its own](../self-hosting/upgrades.md) instead, and the choice on that page is the updater's.

The app uses the [`kaeso` command](../cli/local.md) it carries, so both know the same installs: what you set up with `kaeso up` shows in the app, and the other way around. The app doesn't put `kaeso` on your terminal's path; [install the command](../cli/install.md) for that.

A Kaeso you set up in the app can't reach servers on this computer, such as LM Studio or Ollama, until you allow it: with **Reach servers on this computer**, on Windows **Reach servers on this PC**, under **Options** or later in the same menu. Its admins can then reach [every server on your computer](model-servers.md#on-your-own-computer). When you changed `compose.override.yaml` in the install's folder by hand, the choice is dimmed, and you change it there. With a rootless Docker on Linux, only the menu has the choice, and [Docker's own settings](../cli/local.md#rootless-docker) have to allow it first.

## Add an instance

An instance is one Kaeso install in the app.

1. Open the selector with Ctrl+Shift+O. The app opens it by itself at first launch.
2. Type the install's address, such as `kaeso.example.com`, and press Enter.
3. The app checks that Kaeso answers there, adds the instance and opens its sign-in page.

An address without `https://` or `http://` uses HTTPS. Addresses on this computer or the local network, such as `localhost`, `kaeso.local` or `192.168.1.20`, use HTTP unless you type `https://`. The app names the instance after its address.

Before you add your first instance, **Open the demo** adds Kaeso's read-only demo.

## Switch between instances

Press Ctrl+Shift+O, or choose **Switch** in the account menu at the foot of the console's sidebar. Type to filter by name or address, choose an instance with the arrow keys, and press Enter. Esc or **Back** takes you back to the instance you came from, which the list marks **Current**.

You can also open an instance from the **Instance** menu, or with Ctrl+1 to Ctrl+9 for the first nine. The app starts with the instance you used last, in the app or with `kaeso`.

Each instance in the selector has a **…** button with a menu: **Rename…**, **Move up** and **Move down**, **Open in browser**, **Copy address** and **Remove…**. An install on this computer [has more](#look-after-an-install-on-this-computer), and **Delete…** in place of **Remove…**. The name shows in the app and in `kaeso`, and two instances can't share one.

## Share instances with kaeso

The app and the [`kaeso` command](../cli/index.md) keep one list of instances on this computer. An instance you add, rename or remove in one shows in the other within a second, while both run.

- **Sign-ins stay apart.** The app signs in with the console's cookie and `kaeso` with a token of its own, so you sign in once in each.
- **Opening an instance in the app doesn't change the one `kaeso` runs against.** Only `kaeso instance use` and `kaeso login` do. The first instance you add becomes that instance.
- **Removing an instance removes it from both.** The app deletes its cookies and storage, and `kaeso` loses its sign-in on this computer.

When you update from a version that kept a list of its own, the app moves those instances into the shared list once. Each keeps its name, its place and its sign-in.

Closing the window quits the app.

## Sign in

The app signs you in through your default browser, where single sign-on, passkeys and your password manager work as usual.

1. On the instance's sign-in page in the app, choose **Continue in browser**.
2. Sign in in the browser, if you aren't signed in there already.
3. The browser asks "Open the Kaeso app as …?" with your name and email address. Choose **Open Kaeso**, and let the browser open the link if it asks.

The app comes to the front with the console open, signed in. The steps between the app, the browser and the install are those of the app for Mac ([sign in](desktop-app.md#sign-in)): a one-time code, good for 60 seconds, that works only with a secret that never leaves the app.

The app's session is its own: it shows under **Settings** › **Account** › **Sessions**, and signing out in the browser doesn't sign out the app. On installs with browser sign-in, single sign-on never runs inside the app. When a page heads for an identity provider, the app starts the browser sign-in instead.

Before a sensitive action, such as rotating a key, the console asks you to confirm it's you. Choose **Continue in browser** and then **Confirm**; the app carries on with what you were doing.

When you connect a ChatGPT or Grok account or an MCP server, the app opens that sign-in in your default browser too, and the page in the app shows the result by itself ([sign in to other services](desktop-app.md#sign-in-to-other-services)).

Older installs show no **Continue in browser**. Sign in on the page in the app with your password, or through single sign-on.

## Use the console in the app

- **Other sites.** A link to another site opens in your default browser. A page of the install that the console opens in a window of its own is a small window of the app.
- **Other apps.** An email link opens your mail app. A link to another app's address, such as **Add to VS Code**, a file or a network share, asks first with **Open this address in another app?** and the address; nothing opens until you choose **Open**.
- **Downloads** go to your Downloads folder. A file whose name is taken gets a number, such as `usage (1).csv`.
- **Zoom** with Ctrl+=, Ctrl+- and Ctrl+0. Each instance remembers its zoom.
- **Print** the page with Ctrl+P.
- **Open in Browser** and **Copy Address**, in the **Instance** menu, open the page in your default browser or copy its address.
- **Coding tools.** **Connect a coding tool** on a project's **API keys** page shows the `kaeso setup` command to run in a terminal; the app doesn't change your coding tools' settings itself ([connect coding tools](../cli/setup.md)).
- **Settings…**, in the **File** menu, opens **Settings** › **Account** › **Appearance**. The window follows the console's **Theme**, and **System** follows your desktop. The sidebar rows of the app for Mac don't exist here.

The app speaks English, German or Simplified Chinese, following your system's language.

## How the app updates

The app for Windows and the AppImage update themselves. They look for a new version when the app starts and then once a day. **Help** › **Check for Updates…** looks at once, and says when you have the newest version.

In the app, **Settings** › **Account** › **Desktop**, which browsers don't show, has the app's version, **Check for updates**, which looks at once as the menu item does, and one switch, **Install updates automatically**:

- **On**, at first: the app downloads a new version in the background and installs it when you quit the app. On Windows the installer shows its progress for a moment; the AppImage is replaced, and the next start opens the new version.
- **Off**: the app asks first. A dialog shows the new version and what's new in it. **Install and Relaunch** downloads and installs it and opens the same instance again, and **Later** asks again the next day. Nothing downloads before you choose.

**Check for Updates…** always asks before it installs, whichever you chose. The app keeps the choice for your user account, for every instance. An update it downloaded before you turned the switch off installs when you quit the app.

A deb or rpm package belongs to your system's package manager, so the app doesn't replace it: **Desktop** says the app doesn't update itself. When a new version comes out, the app tells you once, and **Open Release Page** shows its packages. Install the new package the way you installed this one.

The app takes updates only from Kaeso's stable releases on GitHub, and only with Kaeso's signature. It never installs a pre-release.

## Keyboard shortcuts

The console's own shortcuts, such as Ctrl+K, work in the app too ([find your way around the console](index.md#find-your-way-around-the-console)). On Windows, Alt and a menu's underlined letter open that menu. On Linux, Ctrl and the plus key zoom in too, and the number pad zooms and opens instances. On Windows, plus and minus zoom wherever your keyboard layout has them: on a French keyboard, Ctrl and the key that types a minus zoom out, and Ctrl+Shift+6 opens the sixth instance. A key that types a letter with AltGr on your layout, such as O on a Polish keyboard, types that letter and runs no shortcut.

### Instances

| Shortcut | Does |
| --- | --- |
| Ctrl+Shift+O | Switch instance |
| Ctrl+1 to Ctrl+9 | Open one of the first nine instances |
| Ctrl+Shift+N | Add an instance |
| Ctrl+Alt+O | Open the page in your browser |
| Ctrl+Shift+Alt+C | Copy the page's address |

### Pages

| Shortcut | Does |
| --- | --- |
| Alt+← and Alt+→ | Go back and forward |
| Ctrl+R or F5 | Reload the page |
| Ctrl+=, Ctrl+- and Ctrl+0 | Zoom in, zoom out and actual size |
| Ctrl+P | Print the page |

### The window

| Shortcut | Does |
| --- | --- |
| Ctrl+Alt+S | Show or hide the sidebar |
| Ctrl+, | Open the appearance settings |
| F11 | Enter or leave full screen |
| Ctrl+Q on Linux, Alt+F4 on Windows | Quit the app |
| F1 | Open this page |

### The instance selector

| Shortcut | Does |
| --- | --- |
| ↑ and ↓ | Choose an instance |
| Enter | Open it, or add the address you typed |
| Esc | Clear what you typed, or close the selector |

## Privacy

Each instance keeps its own cookies, storage and cache, apart from the other instances and your browsers. You can be signed in to several installs at once, even as different people.

Removing an instance, in the app or with `kaeso instance remove`, deletes its cookies and storage, and the app and `kaeso` forget its address. Removing it in the app also deletes the sign-in `kaeso` stored for it on this computer. The install and your account don't change. The app's and the command's sessions stay under **Settings** › **Account** › **Sessions** until they expire; end them there to sign them out at once ([sign out other browsers](account.md#sign-out-other-browsers)).

The app connects only to the instances you add, and to GitHub to check for updates. An install on this computer also comes from GitHub, and Docker downloads its images from the registries they are published in. The app keeps each instance's data in your user profile: under `%APPDATA%\app.kaeso.desktop` on Windows and `~/.local/share/app.kaeso.desktop` on Linux. The list of instances is the [file it shares with `kaeso`](../cli/instance-list.md#where-the-list-is).

## Fix problems

### "Docker doesn't let Kaeso in"

Your account may not use Docker. On Linux, add it to the group `docker` ([Docker's guide](https://docs.docker.com/engine/install/linux-postinstall/)). On Windows, an administrator adds it to the group `docker-users` ([Docker's guide](https://docs.docker.com/desktop/setup/install/windows-permission-requirements/)). Then sign out of your computer and in again, and choose **Try again**. A member of the group `docker` can do anything on the computer, so add only accounts you trust.

### "Port 8080 is taken"

Another program uses the port. **Use port 8081** takes the next free one, and **Choose another port…** lets you name one. An install that exists keeps its port: quit the other program, then try again.

### "No Kaeso install answers at this address."

Something answers at the address, but not Kaeso, such as a proxy in front of the install that asks you to sign in first.

1. Open the address in your browser and check that it shows the console's sign-in page.
2. If it does, choose **Add anyway** in the selector.

### "Can't reach this address."

The name doesn't resolve, the server is down, a VPN is off, or the certificate isn't trusted. Open the address in your browser, fix what it reports, and press Enter in the selector again.

### "Addresses on the internet need https://."

The app opens public addresses only over HTTPS; plain HTTP works only on this computer and the local network. Serve the install over HTTPS ([domains and TLS](../self-hosting/domains-and-tls.md)), or enter its address on the local network.

### The browser doesn't come back to the app

The browser hands the sign-in to the app through a `kaeso://` link. On Linux, an AppImage registers that link when it first runs, so open the app once from the file you keep and don't move the file afterwards. If the browser asks whether to open the link, allow it. Then choose **Continue in browser** in the app again.

### "Can't reach kaeso.example.com"

The install doesn't answer, or this computer is offline. Reloading a page while the install doesn't answer shows this screen too. The app keeps trying and shows the console once the install answers. Choose **Try again** to reload at once, **Open in browser** to see what a browser reports, or **Switch instance** to open another instance.

### "This copy of the app doesn't update itself."

**Settings** › **Account** › **Desktop** says this when your system's package manager installs the app, from a deb or rpm package ([how the app updates](#how-the-app-updates)), or when you built the app yourself or it comes from a build without Kaeso's update key. Download the newest package from the release page and install it over the old one.

### The selector says your instance list can't be read

The app found an `instances.json` it can't use: a newer version of Kaeso wrote it, it isn't valid JSON, or the app may not read or write it. The app shows the instances it last read, changes nothing in the file and deletes no data. Update the app, or repair or move the file the message names; the notice goes away by itself.

## Next steps

- [Account and language](account.md): Keep your account secure, and choose your theme and language.
- [Sign-in and single sign-on](../self-hosting/sign-in.md): See what the sign-in page offers, and how to get back in.
- [Installation](../self-hosting/installation.md): Install Kaeso on a server to connect the app to.

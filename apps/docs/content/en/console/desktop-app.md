---
title: Kaeso app for Mac
nav: App for Mac
description: Use the console in a Mac window of its own, run a Kaeso on your Mac, switch between your installs, and sign in through your browser.
order: 26
---

The Kaeso app for Mac shows the console of every install you use in a native window, with menus and keyboard shortcuts of its own. It also sets up a Kaeso of your own on your Mac and runs it there. Add your installs once, then switch between them with ⇧⌘O.

![The Kaeso app for Mac showing an organization's overview, with the window buttons and the page's title on one line](images/mac-app-console.webp "The app for Mac: the console in a window of its own, with the window buttons and the page's title on one line.")

## Before you begin

- A Mac with macOS 14 Sonoma or later.
- To run Kaeso on this Mac: Docker Desktop, OrbStack or Colima, with 4 GB of memory and 5 GB of free disk for Docker. Without one of them, the app shows where to get it.
- To connect to a Kaeso that runs already: its address, such as `kaeso.example.com`.

## Install the app

1. Download `Kaeso-{{version}}.dmg` from the assets of [Kaeso's latest release](https://github.com/logicplanes/kaeso/releases/latest) on GitHub.
2. Open it and drag **Kaeso** onto **Applications**.
3. Open Kaeso from your Applications folder.

The app opens with two ways to begin: **Run Kaeso on this Mac** and **Connect to a Kaeso**. It is signed with a Developer ID and notarized, so macOS opens it like any app from an identified developer.

### Build the app yourself

To change the app, build it from Kaeso's repository instead. You need Xcode 26 or later, [XcodeGen](https://github.com/yonaskolb/XcodeGen), Python 3.11 or later and [rustup](https://rustup.rs), which builds the `kaeso` command inside the app. Install XcodeGen and Python with Homebrew and get the code of this release:

```bash
brew install xcodegen python
git clone --depth 1 --branch v{{version}} \
  https://github.com/logicplanes/kaeso.git
cd kaeso
```

Build the app and pack it into a disk image. The script signs the app for this Mac only and prints the disk image's path, such as `apps/desktop/build/release/Kaeso-{{version}}.dmg`:

```bash
apps/desktop/scripts/package.sh
```

Open the disk image and drag **Kaeso** onto **Applications**, as above. An app you built yourself never checks for updates, so build each new release the same way.

## Set up Kaeso on this Mac

The app sets up a whole Kaeso with its databases in Docker on your Mac. You need no terminal and no server.

1. Choose **Run Kaeso on this Mac** when the app opens for the first time. Later, choose **New Kaeso on this Mac…** at the foot of the selector or in the **Instance** menu.
2. Choose **Set Up**. **Options** has the name, `local` at first, and the port, the first free one from 8080.
3. The app starts Docker if it isn't running, downloads Kaeso and starts it. The download takes a few minutes.
4. Create your account on the page that opens.

![The app setting up Kaeso: Docker is started, 147 of 419 MB are downloaded, and about 2 minutes are left](images/mac-app-setting-up.webp "Setting up Kaeso: each step, and how long the download still takes.")

You can close the window meanwhile. The Kaeso icon in the Dock shows how much is done, and a notification says when Kaeso is ready; macOS asks you once whether Kaeso may send them. **Cancel** stops the setup. What was downloaded stays, and **Set Up** goes on from there.

This Kaeso answers only on your Mac, at an address such as `http://localhost:8080`, and keeps its data there. It keeps running when you quit the app, and unless you stopped it, it comes back whenever Docker starts.

The app and the [`kaeso` command](../cli/local.md) manage the same installs: one you made with `kaeso up` is in the app too, and the command knows the ones you set up here. In a terminal, `kaeso` keeps working with the [instance you chose](../cli/instance-list.md); `kaeso instance use local` switches to the new one. The app doesn't put `kaeso` on your terminal's path; [install the command](../cli/install.md) for that.

A Kaeso you set up in the app can't reach servers on your Mac, such as LM Studio or Ollama, until you allow it: with **Reach Servers on This Mac** under **Options**, or [later in its menu](#manage-the-kaeso-on-this-mac). Its admins can then reach [every server on your Mac](model-servers.md#on-your-own-computer).

### Get Docker

On a Mac without Docker, the app lists Docker Desktop, OrbStack and Colima. Each opens its website in your browser. Install one and open it, and the setup goes on by itself.

### Set up on a server instead

A Kaeso on your Mac is for you alone. For a team, choose **Set up on a server instead** and type your domain: the app shows the command to run on the server, and **Connect** then adds that install. The [installation guide](../self-hosting/installation.md) has the details.

## Manage the Kaeso on this Mac

Control-click it in the selector, or open the **Instance** menu while you use it:

- **Start**, **Stop** and **Restart**. A stopped Kaeso keeps its data, and its page in the app has a **Start** button, too.
- **Update to …** shows when there is a newer release, with **What's New in …** beside it. Kaeso restarts for the update. When a release asks for steps by hand, the app shows them first.
- **Install Updates Automatically** is off until you turn it on. The app then installs a new release by itself once it has been in the background for 10 minutes and nothing else is under way. Kaeso restarts for it, and requests running at that moment end. A release that asks for steps by hand waits for you. The switch is missing where Kaeso's own [updater](../self-hosting/upgrades.md#the-updater) runs.
- **Reach Servers on This Mac** lets its custom providers and MCP servers reach servers such as LM Studio or Ollama. It is off at first, and the app says what it opens before it turns it on. Kaeso restarts for it. When you changed `compose.override.yaml` in its folder by hand, the choice is dimmed, and you change it there.
- **Show Logs** opens a window with the lines of every service as they come. Choose one service, search, or save them to a file.
- **Copy API Address** copies the address your tools use, such as `http://localhost:8080/v1`.
- **Show in Finder** shows the folder with its settings.
- **Delete…** asks you to type its name first.

Its console has **Update now** and the same choice under **Settings** › **Instance** › **Updates** while you use it in the app. The app shows how the update goes, then opens the console again.

> [!WARNING]
> **Delete…** removes this Kaeso's users, keys, settings and request logs for good. Nothing brings them back.

When you quit the app while it sets up a Kaeso or downloads a version, it asks first. **Quit** ends that work cleanly, and it goes on from there next time. The app finishes everything else before it quits, such as a stop, a restart or a deletion. If that takes more than a minute, it asks whether to quit anyway.

## Add an instance

An instance is one Kaeso install in the app.

1. Open the selector with ⇧⌘O. When the app opens for the first time, choose **Connect to a Kaeso**.
2. Type the install's address, such as `kaeso.example.com`, and press Return.
3. The app checks that Kaeso answers there, adds the instance and opens its sign-in page.

![The page Connect to a Kaeso with kaeso.example.com typed in and one row below it that offers to add the address](images/mac-app-add-instance.webp "Add an instance: type the address and press Return.")

An address without `https://` or `http://` uses HTTPS. Addresses on this Mac or the local network, such as `localhost`, `kaeso.local` or `192.168.1.20`, use HTTP unless you type `https://`. The app names the instance after its address, such as **Example** for `kaeso.example.com`.

At the foot of the selector, **Try the demo** adds Kaeso's read-only demo, and **New Kaeso on this Mac…** [sets up one of your own](#set-up-kaeso-on-this-mac).

## Switch between instances

Press ⇧⌘O, or choose **Switch** in the menu of your picture, at the foot of the console's sidebar. Type to filter by name or address, choose an instance with the arrow keys, and press Return. Esc takes you back to the instance you came from, which the list marks **Current**.

![The instance selector with three instances: Example, marked Current, Staging, and Local, which is on this Mac and running](images/mac-app-instance-selector.webp "The selector lists your instances. One on this Mac shows whether it is running.")

You can also open an instance from the **Instance** menu, from the Kaeso icon's menu in the Dock, or with ⌘1 to ⌘9 for the first nine.

The four instances you used last stay loaded, so switching back is instant. The app starts with the instance you used last, or the selector if you left it open.

To rename or remove an instance, Control-click it in the selector and choose **Rename…** or **Remove…** from the menu. The name shows only in the app. The same menu has **Open in Browser** and **Copy Address**. For a Kaeso on this Mac, it has [its commands](#manage-the-kaeso-on-this-mac) instead of **Remove…**.

Closing the window keeps the app running; click its Dock icon to bring it back.

## Sign in

The app signs you in through your default browser, where single sign-on, passkeys and your password manager work as usual.

![The sign-in page of an instance in the app, with the button Continue in browser and a link to sign in with a password instead](images/mac-app-sign-in.webp "The sign-in page in the app: Continue in browser hands the sign-in to your default browser.")

1. On the instance's sign-in page in the app, choose **Continue in browser**.
2. Sign in in the browser, if you aren't signed in there already.
3. The browser asks "Open the Kaeso app as …?" with your name and email address. Choose **Open Kaeso**.

The app comes to the front with the console open, signed in.

```mermaid
sequenceDiagram
  accTitle: Signing in through the browser
  accDescr: The app opens the install's sign-in in the browser. After you confirm, the install gives the browser a one-time code, the browser hands it to the app, and the app trades it for a session of its own.
  participant A as App
  participant B as Browser
  participant K as Kaeso install
  A->>B: Open the sign-in with a challenge
  B->>K: Sign in, if needed
  B->>K: Open Kaeso: ask for a code
  K-->>B: One-time code, good for 60 seconds
  B-->>A: Hand the code to the app
  A->>K: Code and the app's secret
  K-->>A: A new session for the app
```

The code works once, within 60 seconds, and only with a secret that never leaves the app. The app's session is its own: it shows under **Settings** › **Account** › **Sessions**, and signing out in the browser doesn't sign out the app. **Cancel** in the browser, or closing the tab, leaves the app as it was.

On installs with browser sign-in, single sign-on never runs inside the app. When a page heads for an identity provider, the app starts the browser sign-in instead.

### Confirm it's you

Before a sensitive action, such as rotating a key, the console asks you to confirm it's you. In the app, choose **Continue in browser**. If your browser's sign-in is older than the install allows, sign in again there, then choose **Confirm**. The app carries on with what you were doing, on the page you were on. If your account has a password, **Use your password instead** confirms it in the app.

### Sign in to other services

When you connect a ChatGPT or Grok account or an MCP server, the app opens that sign-in in your default browser. Your passkeys, your saved passwords, the accounts you're signed in to, and Apple's and Google's sign-in work there. The page in the app shows the result by itself.

- **ChatGPT** ends on a page that can't load. Copy its address from the browser's address bar and paste it in the app.
- **An MCP server** sends the browser back to Kaeso. If you aren't signed in to Kaeso there, sign in with the account you use in the app. Nobody else can finish a sign-in you started.

On an older install, an MCP server's sign-in opens inside the app, because only the app is signed in to Kaeso there.

### Installs without browser sign-in

Older installs show no **Continue in browser**. Sign in on the page in the app with your password, or through single sign-on. A sign-in link from an email opens in your browser, not in the app.

## Use the console in the app

Everything at the top of the window stands on one line: the window buttons, the button for the sidebar, back and forward, and the page's title with its tabs and buttons. Below it are the sidebar's rail and one card with the panel and the page. Drag an empty part of the line or of the rail to move the window, or double-click it to zoom. A settings page has its name on the line, too.

The button for the sidebar, or `[`, hides the panel and leaves the rail; nothing on the line moves. In a window under 960 pixels there is no room for the panel beside the page: the button brings it over the page, and pressing the button again or choosing a page puts it away. Once the window is wider again, the panel is as you left it. In full screen, everything but the window buttons keeps its place.

Hold the back or forward button to pick a page from a list, or swipe with two fingers.

- **Other sites.** A link to another site opens in your default browser, and so does **Open Link in Browser** when you Control-click any link. A page of another site in the window, such as an identity provider's, shows its address in a bar at the top. The sign-in to another service [opens there too](#sign-in-to-other-services). A page of the install that the console opens in a window of its own is a small window of the app.
- **Other apps.** An email link opens your mail app. A link to another app's address, such as **Add to VS Code**, a file or a network share, asks first with **Open this address in another app?** and the address; nothing opens until you choose **Open**.
- **Downloads** go to your Downloads folder. A file whose name is taken gets a number, such as `usage 2.csv`.
- **Zoom** with ⌘+, ⌘- and ⌘0. Each instance remembers its zoom.
- **Find** text in the page with ⌘F, and **print** the page with ⌘P.
- **Open in Browser** and **Copy Address**, in the **Instance** menu, open the page in your default browser or copy its address.
- **Coding tools.** **Connect a coding tool** on a project's **API keys** page shows the `kaeso setup` command to run in a terminal; the app doesn't change your coding tools' settings itself ([connect coding tools](../cli/setup.md)).

## Choose how the sidebar looks

In the app, **Settings** › **Account** › **Appearance** has two more rows, which browsers don't show:

- **Sidebar**: how the sidebar's rail and the window's edge look, which frame the panel and the page. **Translucent** lets the desktop show through them, as through Finder's sidebar. **Solid** uses the console's own colors.
- **Transparency**: how much of the desktop shows through, from 0 to 100%, and 50% at first. **Solid** shows none.

![The Appearance page in the app with the rows Theme, Language, Sidebar and Transparency](images/mac-app-appearance.webp "Appearance in the app: Sidebar and Transparency are the two rows browsers don't show.")

Press ⌘, to open the page. The app keeps both on this Mac for every instance. The window follows the console's **Theme**, and **System** follows macOS.

## Choose how the app updates

The app looks for a new version once a day. **Kaeso** › **Check for Updates…** looks at once, and says "You're up to date!" when there's nothing newer.

In the app, **Settings** › **Account** › **Desktop**, which browsers don't show, has the app's version, **Check for updates**, which looks at once as the menu item does, and one switch, **Install updates automatically**:

- **On**, at first: the app downloads a new version in the background and installs it when you quit the app. When the app stays open, it installs the new version once it has been in the background for 10 minutes and nobody has used the Mac for a few minutes. It then opens again with the same instance, page and window, and the app you used last stays in front. It waits while a page has a dialog open or text you typed, and while a download runs.
- **Off**: the app asks first. A window shows the new version and what's new in it. **Install Update** downloads and installs it and opens the app again, **Remind Me Later** asks again the next day, and **Skip This Version** asks again only for a later version, or when you choose **Check for Updates…**. Ticking **Automatically download and install updates in the future** in that window turns the switch on.

The app keeps the choice on this Mac for every instance. An update it downloaded before you turned the switch off installs when you quit the app.

The app takes updates only from Kaeso's stable releases on GitHub, and only with Kaeso's signature. It never installs a pre-release.

## Keyboard shortcuts

The console's own shortcuts, such as ⌘K, work in the app too ([find your way around the console](index.md#find-your-way-around-the-console)).

### Instances

| Shortcut | Does |
| --- | --- |
| ⇧⌘O | Switch instance |
| ⌘1 to ⌘9 | Open one of the first nine instances |
| ⇧⌘N | Add an instance |
| ⌥⌘O | Open the page in your browser |
| ⌥⇧⌘C | Copy the page's address |

### Pages

| Shortcut | Does |
| --- | --- |
| ⌘[ and ⌘] | Go back and forward |
| ⌘R | Reload the page |
| ⇧⌘R | Reload it from the instance, without the cache |
| ⌘F | Find in the page |
| ⌘G and ⇧⌘G | Go to the next or previous match |
| ⌘E | Find the selected text |
| ⌘+, ⌘- and ⌘0 | Zoom in, zoom out and actual size |
| ⌘P | Print the page |

### The window

| Shortcut | Does |
| --- | --- |
| ⌃⌘S | Show or hide the sidebar |
| ⌘, | Open the appearance settings |
| ⌃⌘F | Enter or leave full screen |
| ⌘W | Close the window |
| ⌘? | Open this page |

### The instance selector

| Shortcut | Does |
| --- | --- |
| ↑ and ↓ | Choose an instance |
| Return | Open it, or add the address you typed |
| ⌘Return | Add the address although no Kaeso answered |
| Esc | Clear what you typed, or close the selector |

## Privacy

Each instance keeps its own cookies, storage and cache, apart from the other instances and your browsers. You can be signed in to several installs at once, even as different people.

Removing an instance deletes its cookies and storage, and the app forgets its address. The install and your account don't change. The app's session stays under **Settings** › **Account** › **Sessions** until it expires; end it there to sign it out at once ([sign out other browsers](account.md#sign-out-other-browsers)).

The app connects only to the instances you add, and to GitHub to check for updates. Setting up or updating a Kaeso on this Mac also downloads Kaeso from GitHub and its databases from Docker Hub. Only an instance's own pages may use the microphone, to record a prompt in the playground, after macOS asks you.

## Fix problems

### "“Local” is in OrbStack" or "“Local” is in another Docker"

You set this Kaeso up in one Docker, and this Mac uses another one now, which doesn't have its data. The app started nothing, so nothing is lost. Start the Docker it names, or restart it if it's running, and choose **Try Again**.

### "No Kaeso install answers at this address."

Something answers at the address, but not Kaeso, such as a proxy in front of the install that asks you to sign in first.

1. Open the address in your browser and check that it shows the console's sign-in page.
2. If it does, choose **Add Anyway** in the selector, or press ⌘Return.

### "Can't reach this address."

The name doesn't resolve, the server is down, a VPN is off, or the certificate isn't trusted. Open the address in Safari, which trusts the same certificates as the app, fix what it reports, and press Return in the selector again.

### The selector doesn't offer to add an `http://` address

The app opens public addresses only over HTTPS; plain HTTP works only on this Mac and the local network. Serve the install over HTTPS ([domains and TLS](../self-hosting/domains-and-tls.md)), or enter its address on the local network.

### The browser doesn't ask to open Kaeso

A sign-in link from an email opens a new tab, which doesn't know the app asked. Choose **Continue in browser** in the app again: the browser is signed in now and asks at once.

### "This sign-in has expired or was already used; start again from the app."

The code was older than 60 seconds or was used already. Choose **Try again** in the app.

### "Your browser is signed in to another account; sign in there as … and try again."

The browser confirmed someone other than the person signed in to the app. Sign out in the browser, sign in there as the person the message names, and choose **Try again** in the app.

### "Can't reach kaeso.example.com"

The install doesn't answer, or this Mac is offline. The app keeps trying, soon and then once a minute, and shows the console once the install answers. Choose **Try Again** to reload at once, or **Switch Instance…** to open another instance.

## Next steps

- [Account and language](account.md): Keep your account secure, and choose your theme and language.
- [Sign-in and single sign-on](../self-hosting/sign-in.md): See what the sign-in page offers, and how to get back in.
- [Installation](../self-hosting/installation.md): Install Kaeso on a server to connect the app to.

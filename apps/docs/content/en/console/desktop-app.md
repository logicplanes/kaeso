---
title: Kaeso app for Mac
nav: App for Mac
description: Use the console in a Mac window of its own, switch between your Kaeso installs, and sign in through your browser.
order: 26
---

The Kaeso app for Mac shows the console of every install you use in a native window, with its own sidebar, menus and keyboard shortcuts. Add your installs once, then switch between them with ⇧⌘O.

![The Kaeso app for Mac showing an organization's overview, with the window buttons in the head of the console's sidebar](images/mac-app-console.webp "The app for Mac: the console in a window of its own, with the window buttons in the sidebar's head.")

## Before you begin

- A Mac with macOS 14 Sonoma or later. The Liquid Glass sidebar needs macOS 26 Tahoe or later.
- The address of a Kaeso install, such as `kaeso.example.com`. Without one, try the demo.

## Install the app

1. Download `Kaeso-{{version}}.dmg` from the assets of [Kaeso's latest release](https://github.com/logicplanes/kaeso/releases/latest) on GitHub.
2. Open it and drag **Kaeso** onto **Applications**.
3. Open Kaeso from your Applications folder.

The app opens with the instance selector. It is signed with a Developer ID and notarized, so macOS opens it like any app from an identified developer.

### Build the app yourself

To change the app, build it from Kaeso's repository instead. You need Xcode 26 or later, [XcodeGen](https://github.com/yonaskolb/XcodeGen) and Python 3.11 or later. Install XcodeGen and Python with Homebrew and get the code of this release:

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

## Add an instance

An instance is one Kaeso install in the app.

1. Open the selector with ⇧⌘O. The app opens it by itself at first launch.
2. Type the install's address, such as `kaeso.example.com`, and press Return.
3. The app checks that Kaeso answers there, adds the instance and opens its sign-in page.

![The instance selector with kaeso.example.com typed in and one row below it that offers to add the address](images/mac-app-add-instance.webp "Add an instance: type the address and press Return.")

An address without `https://` or `http://` uses HTTPS. Addresses on this Mac or the local network, such as `localhost`, `kaeso.local` or `192.168.1.20`, use HTTP unless you type `https://`. The app names the instance after its address, such as **Example** for `kaeso.example.com`.

At the foot of the selector, **Try the demo** adds Kaeso's read-only demo, and **Install Kaeso** opens the [installation guide](../self-hosting/installation.md).

## Switch between instances

Press ⇧⌘O, or choose **Switch** in the account menu at the foot of the console's sidebar. Type to filter by name or address, choose an instance with the arrow keys, and press Return. Esc takes you back to the instance you came from, which the list marks **Current**.

![The instance selector open over the console, listing the instance Example with its address, marked Current](images/mac-app-instance-selector.webp "The selector lists your instances; the one you came from is marked Current.")

You can also open an instance from the **Instance** menu, from the Kaeso icon's menu in the Dock, or with ⌃⌘1 to ⌃⌘9 for the first nine.

The four instances you used last stay loaded, so switching back is instant. The app starts with the instance you used last, or the selector if you left it open.

To rename or remove an instance, Control-click it in the selector and choose **Rename…** or **Remove…** from the menu. The name shows only in the app. The same menu has **Open in Browser** and **Copy Address**.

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

The code works once, within 60 seconds, and only with a secret that never leaves the app. The app's session is its own: it shows under **Account** › **Sessions**, and signing out in the browser doesn't sign out the app. **Cancel** in the browser, or closing the tab, leaves the app as it was.

On installs with browser sign-in, single sign-on never runs inside the app. When a page heads for an identity provider, the app starts the browser sign-in instead.

### Confirm it's you

Before a sensitive action, such as rotating a key, the console asks you to confirm it's you. In the app, choose **Continue in browser**. If your browser's sign-in is older than the install allows, sign in again there, then choose **Confirm**. The app carries on with what you were doing, on the page you were on. If your account has a password, **Use your password instead** confirms it in the app.

### Installs without browser sign-in

Older installs show no **Continue in browser**. Sign in on the page in the app with your password, or through single sign-on. A sign-in link from an email opens in your browser, not in the app.

## Use the console in the app

The window buttons sit in the head of the sidebar, beside the button for the sidebar. The clock, back and forward stand where the sidebar's first row ends, or beside the sidebar button while the sidebar is hidden, and in full screen these buttons keep their place above the sidebar. Hold the back or forward button to pick a page from a list, or swipe with two fingers.

- **Other sites.** A link to another site opens in your default browser, and so does **Open Link in Browser** when you Control-click any link; ⌘-click a link of the console to open it in a new tab. A page of another site in the window, such as an identity provider's, shows its address in a bar at the top. Windows the console opens itself, such as a provider's sign-in, open as small windows of the app.
- **Other apps.** An email link opens your mail app. A link to another app's address, such as **Add to VS Code**, a file or a network share, asks first with **Open this address in another app?** and the address; nothing opens until you choose **Open**.
- **Downloads** go to your Downloads folder. A file whose name is taken gets a number, such as `usage 2.csv`.
- **Zoom** with ⌘+, ⌘- and ⌘0. Each instance remembers its zoom.
- **Find** text in the page with ⌘F, and **print** the page with ⌘P.
- **Open in Browser** and **Copy Address**, in the **Instance** menu, open the page in your default browser or copy its address.
- **Coding tools.** **Connect a coding tool** on a project's **API keys** page shows the `kaeso setup` command to run in a terminal; the app doesn't change your coding tools' settings itself ([connect coding tools](../cli/setup.md)).

## Open pages in tabs

Each instance keeps its pages in tabs on the title bar, from the left edge of the page beside the sidebar. Every tab is as wide as the others, with the page's icon from the sidebar and its name, followed by the project's for a project's page, and the tab in front stands out from the bar. Switching is instant, and the sidebar stays as it is.

- **Open a tab** with ⌘T or the **+** after the tabs: it opens at the end of the row, on the instance's home page.
- **Open a link in a new tab**: ⌘-click a link of the console, click it with the middle mouse button, or Control-click it and choose **Open Link in New Tab**. The tab opens behind the one in front; ⇧⌘-click brings it forward.
- **Switch tabs** by clicking one, with ⌃Tab and ⌃⇧Tab, or with ⌘1 to ⌘8 for a tab by its place and ⌘9 for the last one. When the tabs don't fit, the **⌄** at the end of the bar lists them all.
- **Move a tab** by dragging it along the bar.
- **Close a tab** with its **×**, which shows when the pointer is over it, with the middle mouse button or with ⌘W. ⇧⌘T opens the tab you closed last again. Closing the last tab closes the window.
- **Control-click a tab** for **Close tab**, **Close other tabs**, **Duplicate tab** and **Copy link**.

Back and forward, and the lists they show when you hold them, follow the pages of the tab in front. The clock beside them lists the last 15 pages you opened in the instance's tabs; choose one to go back to it. In a narrow window the tabs share the console's own bar; those that don't fit wait in the **⌄**.

Every tab keeps its page as you left it: its filters, where it was scrolled, an open request and an answer still coming in the playground. The eight tabs you looked at last stay ready; another tab draws its page again from what the app has already loaded when you choose it, scrolled as before. The tabs share the instance's sign-in. Each instance keeps its own tabs, and the app opens them again where you left them the next time it starts.

## Choose how the sidebar looks

In the app, **Account** › **Appearance** has two more rows, which browsers don't show:

- **Sidebar**: **Translucent** lets the desktop show through the sidebar, as in Finder. **Liquid Glass**, on macOS 26 or later, floats the sidebar as a pane of glass, with the page as a card beside it. **Solid** uses the console's own colors.
- **Transparency**: how much of the desktop shows through the sidebar, from 0 to 100%, and 50% at first. **Solid** shows none.

![The Appearance page in the app with the rows Theme, Language, Sidebar and Transparency](images/mac-app-appearance.webp "Appearance in the app: Sidebar and Transparency are the two rows browsers don't show.")

Press ⌘, to open the page. The app keeps both on this Mac for every instance. The window follows the console's **Theme**, and **System** follows macOS.

## Choose how the app updates

The app looks for a new version once a day. **Kaeso** › **Check for Updates…** looks at once, and says "You're up to date!" when there's nothing newer.

In the app, **Account** › **Desktop**, which browsers don't show, has the app's version, **Check for updates**, which looks at once as the menu item does, and one switch, **Install updates automatically**:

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
| ⌃⌘1 to ⌃⌘9 | Open one of the first nine instances |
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

### Tabs

| Shortcut | Does |
| --- | --- |
| ⌘T | Open a new tab |
| ⌘W | Close the tab |
| ⇧⌘T | Open the tab you closed last again |
| ⌃Tab and ⌃⇧Tab | Show the next or previous tab |
| ⌘1 to ⌘9 | Show a tab by its place, ⌘9 the last one |

### The window

| Shortcut | Does |
| --- | --- |
| ⌃⌘S | Show or hide the sidebar |
| ⌘, | Open the appearance settings |
| ⌃⌘F | Enter or leave full screen |
| ⇧⌘W | Close the window |
| ⌘? | Open this page |

### The instance selector

| Shortcut | Does |
| --- | --- |
| ↑ and ↓ | Choose an instance |
| Return | Open it, or add the address you typed |
| ⌘Return | Add the address although no Kaeso answered |
| Esc | Clear what you typed, or close the selector |

## Privacy

Each instance keeps its own cookies, storage and cache, apart from the other instances and your browsers. The app keeps the addresses and titles of an instance's tabs and the last pages you opened in them on this Mac, and forgets them when you remove the instance. You can be signed in to several installs at once, even as different people.

Removing an instance deletes its cookies and storage, and the app forgets its address. The install and your account don't change. The app's session stays under **Account** › **Sessions** until it expires; end it there to sign it out at once ([sign out other browsers](account.md#sign-out-other-browsers)).

The app connects only to the instances you add, and to GitHub to check for updates. Only an instance's own pages may use the microphone, to record a prompt in the playground, after macOS asks you.

## Fix problems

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

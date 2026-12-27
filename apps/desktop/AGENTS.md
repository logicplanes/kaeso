# AGENTS.md

Rules for the Kaeso app for Mac, `apps/desktop`. The root [`AGENTS.md`](../../AGENTS.md) holds the definition of done and the rules for the whole repository; the commands below run from `apps/desktop`.

## What the app is

The **Kaeso app for Mac**: a native window around the [console](../console) of every Kaeso install a person adds, with the sidebar in a macOS material, menus, keyboard shortcuts, an instance selector and sign-in through the browser. People read about it in [Kaeso app for Mac](https://docs.kaeso.app/console/desktop-app) (`apps/docs/content/<language>/console/desktop-app.md`), which the Help menu opens; keep that page's path.

- **Is:** an AppKit app, with SwiftUI for the instance selector and the page's problem screen, sandboxed and signed with the hardened runtime. Each instance is one `WKWebView` with a website data store of its own (`WKWebsiteDataStore(forIdentifier:)`), so cookies and storage never cross between installs.
- **Is not:** a second console. Every screen of an install is the console's own page; the app adds the window, the selector and what the bridge below carries. A feature people see in the console belongs in `apps/console`, with the app's part in the same pull request.
- **Is not:** an API client. Besides loading pages, the app calls only `GET /platform/v1/auth/methods`, without cookies, to check that an address is Kaeso and whether it offers browser sign-in, and a release build's updater reads `appcast.xml` from the latest GitHub release. The session lives in the console's cookie; the app never reads or stores a session or a key. `UserDefaults` holds the instances, their zoom, the last page's look, the sidebar's appearance and the update choice, and across an update's relaunch the page in front and how the window looked.

## Setup and commands

macOS 14 or later to run the app; Xcode 26 or later, with the macOS 26 SDK for the Liquid Glass of the find bar and the instance selector and for the Icon Composer icon, and [XcodeGen](https://github.com/yonaskolb/XcodeGen) to build it.

```sh
brew install xcodegen
xcodegen generate
xcodebuild -project Kaeso.xcodeproj -scheme Kaeso -configuration Debug -derivedDataPath build build CODE_SIGN_IDENTITY=-
open build/Build/Products/Debug/Kaeso.app
xcodebuild test -project Kaeso.xcodeproj -scheme Kaeso -destination "platform=macOS" -derivedDataPath build CODE_SIGN_IDENTITY=-
```

`xcodegen generate` writes `Kaeso.xcodeproj` from `project.yml`; run it again after adding, moving or removing a file. `test` builds the app and runs `KaesoTests` inside it, as the **App for Mac** job in CI does on the newest macOS runner whenever `apps/desktop` changes. CI also sets `TEST_RUNNER_KAESO_FULL_SCREEN_TESTS=1`, which runs the trips through full screen with the green button; they take the screen, so set it locally only on a Mac nobody is using. To run a build beside a copy of the app you use, give it its own bundle identifier and folder, such as `KAESO_BUNDLE_ID=app.kaeso.desktop.dev` and `-derivedDataPath build/dev`: the sandbox then gives it its own instances, cookies and settings. `KAESO_VERSION=<version>` and `KAESO_BUILD=<number>` set the version About shows.

## Updates and releases

Release builds update themselves with [Sparkle](https://sparkle-project.org) 2, pinned exactly in `project.yml`. `Updates` starts `SPUStandardUpdaterController` only when the build has the updater's public key, `KAESO_SPARKLE_PUBLIC_KEY`, which only the Release workflow passes, and only then does the app menu show **Check for Updates…**, Sparkle's own check, below About; every other build has no updater and no choice. The feed is `appcast.xml` of the latest GitHub release, which a pre-release never is. The app is sandboxed, so Sparkle installs through its Installer XPC service: `SUEnableInstallerLauncherService` in `Info.plist` and the `-spks` and `-spki` mach-lookup entitlement.

The console's Desktop page, under Account and only inside the app, shows the app's version, a **Check for updates** button that runs the same check as the menu item (the bridge's `check-for-updates`, below), and the choice whether updates install by themselves, the default, or Sparkle asks first (the bridge's `updates`). `UpdateChoice` keeps the choice under its own key, `updates.automatic`, since Sparkle's own setting can still hold an answer to the question Sparkle asks when `Info.plist` sets no default. At every launch `Updates` turns Sparkle's checks on (`SUEnableAutomaticChecks`, once a day), so an earlier "no" never turns them off, and sets Sparkle's automatic downloads (`SUAutomaticallyUpdate`) to the choice. Ticking "Automatically download and install updates in the future" in Sparkle's update window changes Sparkle's setting, and `Updates` takes that as the choice too.

- **Automatically:** a downloaded update installs when the app quits. While the app stays open, `QuietInstaller` installs it and relaunches the app once the app has been in the background for 10 minutes and nobody has touched the Mac for 3, or 15 while a window is on screen. It waits while a page has a dialog open or text in its focused field, or a download runs. Before the relaunch the window saves its frame, `PageMemory` the page in front, and `Relaunch` whether the window was shown, minimized, closed or hidden, so the app comes back as it was. The page comes back on any launch within 10 minutes; how the window looked counts only while nobody has touched the Mac since, and so does the app used last, not counting the screen saver or the login window, which then gets the keyboard back.
- **Asking first:** Sparkle shows its update window with the release notes that `scripts/appcast.sh` puts in the feed, and **Install Update**, **Remind Me Later** and **Skip This Version**. `QuietInstaller` is paused, so an update downloaded before someone chose to be asked installs only when the app quits or through **Check for Updates…**, never with a relaunch of its own.

The Release workflow's **App for Mac** job runs `scripts/package.sh`: it builds Release, signs Sparkle's helpers and the app inside out with the hardened runtime, and notarizes and staples the app and `Kaeso-<version>.dmg`. For a stable release, `scripts/appcast.sh` then signs the disk image with Sparkle's `sign_update` and writes `appcast.xml`, with the GitHub release's notes when `RELEASE_NOTES` names them. Both take the build number Sparkle compares from the version (`scripts/build-number.sh`): `1.4.2` is 1040299 and `1.4.2-rc.3` is 1040203, so every release counts higher than the one before without a counter that could restart. Run `scripts/package.sh` without settings for an ad hoc signed disk image of your own; `--help` lists the settings. An ad hoc signature names no team, so the script turns library validation off for it, and a Release build from `xcodebuild` alone can't load Sparkle. [Releasing](https://docs.kaeso.app/development/releasing#the-app-for-mac) has the secrets and keys.

## Where things are

| Path               | Holds                                                                                                                                                               |
| ------------------ | ------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `Kaeso/App/`       | The entry point, the app delegate, the menu bar, the Instance menu, the Dock menu and the updater                                                                   |
| `Kaeso/Auth/`      | The install's sign-in methods and the browser sign-in: PKCE, `ASWebAuthenticationSession`, the `kaeso://` callback                                                  |
| `Kaeso/Instances/` | An instance, how an address is read (`https` by default, `http` only for this Mac and the local network), the probe and the store                                   |
| `Kaeso/Local/`     | A Kaeso on this Mac: its set-up, its page while it is stopped or something is under way, its commands, logs and deletion, and what the `kaeso` command says         |
| `Kaeso/Selector/`  | The instance selector: its model, its view and its window                                                                                                           |
| `Kaeso/Web/`       | One instance's page: the web view, the bridge (`ShellScript.swift`, `shell.css`), links and popups, downloads, dialogs, problems and retries                        |
| `Kaeso/Window/`    | The main window, the titlebar's controls, the find bar, the loading views, the sidebar's material and transparency, the window's frame and the remembered page look |
| `Kaeso/Resources/` | The Icon Composer icon, Kaeso's icons (`Icons.xcassets`), `Localizable.xcstrings` and `InfoPlist.xcstrings`                                                         |
| `HelperInterface/` | What the app and its helper say to each other, compiled into both                                                                                                   |
| `KaesoHelper/`     | The XPC service that runs the bundled `kaeso` command                                                                                                               |
| `StandIn/`         | The `kaeso` of Debug builds and tests: it plays the command's recordings from `crates/kaeso-cli/tests/fixtures`                                                     |
| `KaesoTests/`      | The unit tests, one file per area                                                                                                                                   |
| `project.yml`      | The XcodeGen project: targets, build settings and the Kaeso scheme                                                                                                  |
| `scripts/`         | `package.sh` and `appcast.sh`, which the Release workflow runs, and the disk image's window in `dmg/`                                                               |

## Rules

1. **Swift 6 with complete strict concurrency** (`SWIFT_STRICT_CONCURRENCY: complete` in `project.yml`). Types that touch AppKit or WebKit are `@MainActor`; values that cross actors are `Sendable`. Fix a concurrency warning in `Kaeso/` instead of silencing it with `@unchecked Sendable` or `nonisolated(unsafe)`; only test stubs that Foundation calls on its own threads use them.
2. **XcodeGen owns the project.** Change targets, settings and files through `project.yml`, and never commit `Kaeso.xcodeproj`: it is ignored, and CI fails when it is in the repository.
3. **macOS 14 is the floor.** Newer APIs, Liquid Glass among them, sit behind `if #available(macOS 26, *)` with the macOS 14 look as the fallback.
4. **Every visible word in English, German and Simplified Chinese.** Text goes through `String(localized:)` or a SwiftUI literal into `Kaeso/Resources/Localizable.xcstrings`, with `de` and `zh-Hans` for every string; `Info.plist` strings go into `InfoPlist.xcstrings`. Whole sentences with placeholders, never fragments; German says „Sie“; the [glossary](https://docs.kaeso.app/development/translations) holds the words (an instance is „Instanz“ and 实例). Menu items use the words macOS uses for the same command in each language. `LocalizationTests` fails on an empty or untranslated string, a placeholder that differs, informal German and the wrong punctuation.
5. **Tests in `KaesoTests`**, with XCTest and `@testable import Kaeso`, asserting on what a person sees or what the app does: the address that opens, the message that is refused, the row that is selected. Inject the clock and a `UserDefaults(suiteName:)` of the test's own; no sleeps, no network.
6. **The app's words follow Kaeso's voice**: plain words, a verb first on buttons, no exclamation points, problems that say what to do next. Menu items take macOS's title case.
7. **Comments follow the root rule**: only a reason the code can't say, such as a WebKit quirk or a security invariant.
8. **A visible change shows itself**: pictures before and after, from a build of the commit the branch leaves `origin/dev` at and one of the branch, in light and dark, in every material it touches ([pictures](../../AGENTS.md#pictures)).
9. **Only Kaeso's icons.** `Kaeso/Resources/Icons.xcassets` is written by `node scripts/desktop-icons.mjs` from the repository root, after `pnpm build:packages`, from the UI library's drawings; add an icon to its list, never by hand and never as an SF Symbol. `scripts/desktop-icons.test.mjs` checks both.

## A Kaeso on this Mac

The app sets up, starts, stops, updates and deletes installs on this Mac through the `kaeso` command it brings along, with the events and answers of `kaeso --json local`. Docker does the work; the app never talks to it itself.

- **The sandbox stays on the app.** `KaesoHelper`, an XPC service beside it without a sandbox, runs the command. It takes the closed list in `HelperRequest` and nothing else: a name that fits the rule, a port from 1024, never a path, an argument or an environment. `Arguments` alone turns a request into a command line, and no shell is involved.
- **The helper answers this app alone.** `PeerRule` sets a signing requirement on every connection before it is resumed: this app's identifier with the helper's own team. A build signed ad hoc has no team, so Debug builds compile the rule for the app's own code hash instead, and a Release build doesn't contain it.
- **No page reaches it.** No message of the bridge below leads to the helper or to anything in `Kaeso/Local/`.
- **The link that ends a set-up signs its holder in as the owner.** `SetupLink` describes itself without it; keep it in memory only, out of logs, `UserDefaults`, the pasteboard and the relaunch note.
- **A failure has its own words and its own next step** by its `reason` in `FailureWords`; only one the app doesn't know shows the command's message and hint. Never show a terminal option where the app has a button.

## The bridge with the console

The app and the console talk only through the bridge. Its two halves are `Kaeso/Web/ShellScript.swift` and `apps/console/src/shell/desktop.ts`; change both in the same pull request, with tests on both sides (`ShellMessageTests` here).

### What the app gives the page

Before the page's own code runs, the app injects a script into the main frame of every page it shows. It sets `data-shell="macos"` and `data-shell-sidebar` (`translucent` or `solid`) on `<html>`, the CSS variables `--k-shell-titlebar` and `--k-shell-leading` (the height of the title bar, which AppKit's unified toolbar sets and full screen keeps, with the window buttons, the app's own and the page's header on its centre line, and the room the window's controls take on it from the left edge), `--k-shell-rail`, `--k-shell-inset` and `--k-shell-corner` (the width of the console's rail, `Card.rail`, 52 points, so its icons stand on the red button's axis, and wider only when the page is zoomed in, which `shell.css` hands to the library as `--k-rail-width`, and, for the card that the panel and the page share under the title bar, its distance from the window's right and bottom edges and its corner radius, concentric with the window's), `--k-shell-slide` (how far the page's content starts from its new place when the panel comes or goes, less for a settings page, whose column has a new middle) and `--k-shell-through` (how much of the desktop shows through the sidebar beyond the material's own, which strengthens its quieter text), `data-shell-rail`, by which the console knows an app that lays its rail out itself, `data-shell-card` on the instance's own pages unless its console, of an earlier version, was last seen without a rail: there a page without a sidebar, such as the sign-in, is the same card, `wide` from 64rem, or `always`, at every width, once the console has shown its rail, `data-shell-beside` where the layout beside a sidebar holds and the page's line is the title bar's: from 64rem, and below it where the console says so (below) or the card is there `always`, but never below it in a window a page opened, `data-shell-popup` in a window a page opened, `data-shell-sliding` (`open` or `close`) while the panel beside a rail is on its way, `data-shell-inactive` while another window is in front, adopts `shell.css` as a constructed stylesheet, which the console's content security policy allows, and defines a frozen `window.kaesoShell`:

| Member       | Value                                                                                                                                                             |
| ------------ | ----------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `platform`   | `"macos"`                                                                                                                                                         |
| `post(msg)`  | Sends a message to the app; does nothing when the handler is gone                                                                                                 |
| `appearance` | `{ sidebar, transparency, styles }`: the chosen material, 0 to 1, and the materials this Mac can show                                                             |
| `updates`    | `{ automatic, version }`: whether updates install by themselves, and the app's version; only in a build that updates itself, and only on the instance's own pages |

The app tells the page about changes with a `kaeso:shell` `CustomEvent` on `window`, its `detail.type` one of:

- `geometry`, with `titlebar`, `leading`, `rail`, `inset`, `corner` and `card`, when the window's chrome changes;
- `appearance`, with `sidebar`, `transparency` and `styles`, when the choice changes in any instance;
- `active`, with `active`, when the window comes to the front or another takes its place; the page's part of the title bar dims with the window's buttons;
- `updates`, with `automatic` and `version`, when the update choice changes in any instance or in Sparkle's update window; only the instance's own pages hear it;
- `toggle-sidebar`, from **View › Show Sidebar** and the window's sidebar button, with `pointer` `true` after a click; the script clicks the library's own sidebar button: the page's while the panel beside a rail is hidden, the panel's otherwise, with a click that counts as a pointer's, after which the library slides the panel beside a rail, and the phone bar's menu button in a narrow window of an older console;
- `popup`, in a window a page opened, once it shows a page: it has a title bar of its own, and none of the app's buttons stand on its page;
- `measure`, when the window is back from full screen; the script reports `frame` again at once;
- `sign-in-code`, with `code` and `verifier`, when a recent sign-in confirmed in the browser comes back (below); only the instance's own page hears it, which the page itself checks again against the origin the app writes into the script (`ShellScript.atInstance`), since a navigation can commit between the app's check and the script.

### What the page may send

The page posts `{ type, … }` through `window.kaesoShell.post`; `ShellMessage` parses it and ignores anything else.

| `type`              | Fields                                                              | Accepted from            |
| ------------------- | ------------------------------------------------------------------- | ------------------------ |
| `drag`              |                                                                     | The instance, main frame |
| `theme`             | `value`: `light`, `dark` or none                                    | Any page                 |
| `frame`             | `present`, `collapsed`, `over`, `rail`, `covered`, `width`, `panel` | The instance, main frame |
| `switch-instance`   |                                                                     | The instance, main frame |
| `appearance`        | `sidebar`, `transparency`                                           | The instance, main frame |
| `updates`           | `automatic`: `true` or `false`                                      | The instance, main frame |
| `check-for-updates` |                                                                     | The instance, main frame |
| `browser-sign-in`   | `recent`: `true` for a recent sign-in                               | The instance, main frame |

The `updates` member, event and message, and the `check-for-updates` message, are the same in every app that updates itself, the app for Windows and Linux included; an app whose updates come from a package manager leaves `updates` out, and the console's Desktop page then shows no version, button or choice. `theme` only colors the window's chrome, so an identity provider's page may send it too; what moves the window there is the app's own band above that page, never the page. A window a page opened runs the same script with the same handler, so `InstancePage` takes messages from its own web view alone. Everything that steers the app needs the instance's own origin (scheme, host and port) in the main frame (`ShellMessage.needsInstanceOrigin`, checked in `InstancePage.handle`). Never widen that rule for a new message: a page of another site, or a frame inside the console, must not switch instances, change settings or start a sign-in. The same holds the other way: what the app tells a page about itself (its version, the update choice, a sign-in code) goes only to the instance's own origin: the script at the start of a document compares `window.location.origin` with the instance's (`ShellScript.isOrigin`, before any page code runs), and an event sent later compares it with the origin the app writes into the event (`ShellScript.atInstance`), since the page may have replaced `URL` by then. The user agent names Safari and Kaeso without the app's version, since every site the window shows reads it. Every value in an injected script goes through `ShellScript.literal`.

### Sign-in through the browser

When `auth/methods` says `app_handoff: true`, the console's sign-in page posts `browser-sign-in`. The app opens `/sign-in/app#challenge=…&state=…` in an `ASWebAuthenticationSession` with the `kaeso` callback scheme, checks the returned `state` in constant time, and loads `/sign-in/app-callback#code=…&verifier=…` in the instance's own web view, where the console trades the one-time code for the app's session. On such installs a sign-in page that heads for another site starts the browser sign-in instead (`NavigationPolicy`), so single sign-on never runs inside the app.

Before a sensitive action the console asks for a recent sign-in. In the app its dialog posts `browser-sign-in` with `recent: true`. The app opens `/sign-in/app#…&recent=1`, where the browser confirms the person if its own sign-in is older than the install allows. The app doesn't navigate when the code comes back. It sends a `sign-in-code` event to the page, and only while the page is still on the instance's origin. The waiting dialog trades the code itself and carries on with the action, so the person keeps their page. A request of the other kind replaces a pending sign-in. A second request of the same kind brings the open browser tab forward.

### Selectors that depend on the library

`shell.css` and the injected script find the console's parts by markup that `@logicplanes/kaeso-ui` renders, not by anything the console promises. When the library renames or restructures one of these, change `shell.css` and `ShellScript.swift` in the same pull request and look at the app in every material, in light and dark:

- `[data-app-frame="screen"]`, `[data-sidebar-follows]` and `.sidebar-motion` with `[data-collapsed]`: the frame, the page, which fills the window beside the sidebar, and the sidebar's column, whose width and state the script reports as `frame`;
- `[data-frame-nav="sidebar"]` on the frame: the sidebar stands beside the page, at every width of the window. An older console says nothing: from 64rem its sidebar stands there, and below it a phone bar over the page. The script keeps the answer in `data-shell-beside` on `<html>`, which the layout in `shell.css` goes by;
- `--k-rail-width` on `<html>`: the library's own measure of the rail, which `shell.css` sets for this app;
- `[data-sliding]` on `.sidebar-motion`, `--k-duration-overlay` and `--k-ease-drawer`: the panel on its way, and its time and curve. The library slides the whole page; `shell.css` keeps the card and the line in place and slides the content alone;
- `[data-sidebar-rail]` and `[data-sidebar-panel]` with its first line, `[data-sidebar-head]`, and, over the page, `[data-panel-over]`: the rail, which always stays, on the window's ground below the title bar, and the panel beside it, one card with the page. In the rail, `:is(a, button, [role="img"])` are its tiles and `.size-24` the pictures of the organization, `.rounded-avatar`, and the person; its first child scrolls, with the organization and the search first, a line that `shell.css` hides, and the areas last, and its last child stays at the bottom. `.top-1` in the panel's first line lowers the name in a browser, where that line is taller than the page's title. While the panel is hidden, the column has `[data-collapsed]`, as an older console's whole sidebar has. Under 960px it always is, and only comes over the page, which `[aria-expanded]` on its button says and the script reports as `over`;
- `[data-backdrop]`, and `.fixed.bg-overlay` in older consoles: the backdrop of a dialog or the command palette, under which the app's buttons on the page's line dim, reported as `covered`;
- `[data-k-pointer]` on `<html>`: the library's mark for input by pointer, under which nothing draws a keyboard ring. The script sets it on the instance's own pages from the start and takes it away on every Tab, with a modifier too;
- `[data-sidebar-follows] > header` with its `h1`, its `.tabs-room` (`.wide-tabs` on the header when a page asks for more of it) and its actions last: the page's header, which is the title bar's row. Beside a rail it spans the window from the rail on, with the title right after the window's controls whatever the panel does. Its tabs, `[role="tab"]`, stand in a `[role="tablist"]` that scrolls and is as tall as they are, so `shell.css` gives it room inside for the chosen one's edge and shadow. The count beside a tab's name is `.text-body`, and `.pt-4` on `[data-frame-body]` the room above a page that starts with a card;
- `.app-sidebar-edge`: the handle between the panel and the page, as tall as the card;
- `#boot` in a page with `[data-boot]` on `<html>`: the shape of the page on its way that a newer console draws in a small window;
- `[data-sidebar-follows] > [data-frame-body]` with its `h1`, and `.settings-column`: a page without a header, such as a settings page, which starts below the title bar. Beside a rail `shell.css` puts the settings page's own title on the line, where the other pages have theirs, and starts its content 16 pixels below the card's edge, as every page does, without the room its first part brings, which is `.pt-16` on a toolbar. Any other such page's name the script puts there: beside a rail always, and without one once the title has scrolled away;
- `--k-bg-panel`, `--k-text`, `--k-line` and the sidebar's other tokens: the page's ground, which the script reports as `panel`, and the text, lines and fills that `shell.css` sets again for a sidebar on a material;
- `[data-sidebar-root]`, `[data-sidebar-collapse]` and `[data-sidebar-expand]`: the sidebar, which leaves its top band to the window buttons, and its own buttons, hidden where the window's buttons stand;
- `[data-nav-sheet]`: the sheet an older console opens over the page of a narrow window with its sidebar, which leaves the band free;
- `[data-phone-bar]` and its `button[aria-haspopup="dialog"]`: the bar of a narrow window in older consoles, sized to the titlebar with its actions at its end, and its menu button, hidden;
- `[data-phone-bar] > div > :is(a, svg)` and `[data-sidebar-root] > :first-child > :is(a, svg)`: the wordmark that older consoles put first in the bar of a narrow window and in the sidebar's first row outside every organization, hidden;
- `.sheet-motion` with `[data-side]`: sheets, which open under the title bar's line in a window where the widest, 800px, would reach the window's buttons;
- `.dialog-limits`, `.dialog-limits-top` and `.away`: dialogs; the centered ones of an older console stay below the title band in a short window, and those with `.away` keep clear of it themselves;
- `.h-dvh` and `.min-h-dvh` on a page without a sidebar, as tall as the window in a browser and as the card here;
- `.min-h-dvh > .absolute.top-0.left-0:first-child`: the wordmark on the sign-in screens, hidden because the window's title already names the instance;
- `[data-theme]` on `<html>`: the console's chosen theme, which the script reports as `theme`.

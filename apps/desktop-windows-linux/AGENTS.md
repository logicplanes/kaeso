# AGENTS.md

Rules for the Kaeso app for Windows and Linux, `apps/desktop-windows-linux`. The root [`AGENTS.md`](../../AGENTS.md) holds the definition of done and the rules for the whole repository; the commands below run from the repository root.

## What the app is

The **Kaeso app for Windows and Linux**: a native window around the [console](../console) of every Kaeso install a person adds, with the system's title bar and menu bar, keyboard shortcuts, an instance selector and sign-in through the browser. It does what the [app for Mac](../desktop) does, in one codebase for both systems. People read about it in [Kaeso app for Windows and Linux](https://docs.kaeso.app/console/desktop-app-windows-linux) (`apps/docs/content/<language>/console/desktop-app-windows-linux.md`), which the Help menu opens; keep that page's path.

- **Is:** a [Tauri](https://tauri.app) 2 app. The Rust side in `src-tauri` owns the window, the menus, the instances and every decision about navigation; the page in `src` is the instance selector and the problem screen, built only from `@logicplanes/kaeso-ui`. Each instance is one web view of the system (WebView2 on Windows, WebKitGTK on Linux) with a data folder of its own, `<app data>/instances/<id>`, so cookies and storage never cross between installs.
- **Is not:** a second console. Every screen of an install is the console's own page; a feature people see in the console belongs in `apps/console`, with the app's part in the same pull request.
- **Is not:** an API client. Besides loading pages, the app calls only `GET /platform/v1/auth/methods`, without cookies, to check that an address is Kaeso and whether it offers browser sign-in, and a release build's updater reads `desktop-update.json` from the latest GitHub release. The session lives in the console's cookie; the app never reads or stores a session or a key.
- **Is not:** part of the Cargo workspace. `src-tauri` has its own `Cargo.lock` and `deny.toml`, so the gateway's jobs need neither GTK nor WebKitGTK.

## Setup and commands

Linux needs the GTK and WebKitGTK development packages (`libgtk-3-dev`, `libwebkit2gtk-4.1-dev`, `librsvg2-dev` on Debian and Ubuntu, and `patchelf` and `rpm` to write the packages); Windows needs the MSVC build tools and WebView2, which Windows 11 has.

```sh
pnpm build:packages
pnpm --filter kaeso-desktop app dev
pnpm --filter kaeso-desktop test
pnpm --filter kaeso-desktop build
cargo fmt --check --manifest-path apps/desktop-windows-linux/src-tauri/Cargo.toml
cargo clippy --manifest-path apps/desktop-windows-linux/src-tauri/Cargo.toml --all-targets --locked -- -D warnings
cargo test --manifest-path apps/desktop-windows-linux/src-tauri/Cargo.toml --locked
cargo deny --manifest-path apps/desktop-windows-linux/src-tauri/Cargo.toml check
pnpm --filter kaeso-desktop app build --bundles deb,rpm,appimage
```

The Rust side embeds the built page, so `build` runs before `clippy` and `test`. On Windows the last command takes `--bundles nsis`. The **App for Linux** and **App for Windows** jobs in CI run all of this whenever the app changes, build the packages, and on Linux install the deb and check that its window appears (`scripts/starts.sh`).

## Updates and releases

Release builds update themselves with Tauri's updater. `updates.rs` registers it only when the build has the updater's public key, `KAESO_UPDATER_PUBLIC_KEY`, which only the Release workflow passes; every other build has no updater and no **Check for Updates…** item. The feed is `desktop-update.json` of the latest GitHub release, which a pre-release never is. A package's signature carries the version it was signed for, and `requireSignedVersion` in `tauri.conf.json` refuses a feed that names another, so an older signed package can't be offered as a newer one.

`Installed` reads the kind of package the bundler wrote into the binary. The NSIS installer and the AppImage update themselves; a deb or an rpm belongs to the system's package manager, so the app never replaces it, gives the page no `updates`, and only says once per version that a new one is out, with **Open Release Page**. A binary run from where it was built can't say what it would replace and doesn't update.

A copy that updates itself checks at launch and once a day, and `settings.json` keeps the choice the console's **Account** › **Desktop** page makes (`automatic_updates`, on by default). On, a found update downloads in the background and `Pending` installs it as the app quits (`RunEvent::Exit`), without opening the app again. Off, the app asks first: a dialog shows the version and what's new, the feed's notes (the release's Markdown, which `whats_new` turns into its summary and highlights as plain text), with **Install and Relaunch** and **Later**; nothing downloads before that. **Check for Updates…**, from the Help menu or the page's `check-for-updates`, always asks. To try an update, build with `--debug` and a test key from `tauri signer generate`, sign a package with `tauri signer sign --app-version`, and point `KAESO_UPDATE_FEED` at a feed of your own; only a debug build reads it.

The Release workflow's **App for Windows and Linux** job builds and signs the NSIS installer, the deb, the rpm and the AppImage, and `scripts/desktop-update.mjs` gives them the names a release publishes and writes the feed. [Releasing](https://docs.kaeso.app/development/releasing#the-app-for-windows-and-linux) has the secrets and keys.

## Licences

`src-tauri/deny.toml` allows what the root `deny.toml` allows, and MPL-2.0 for exactly five crates that Tauri needs: `cssparser`, `cssparser-macros`, `selectors`, `dtoa-short` and `option-ext`. Never widen that to a licence-wide allowance. The AppImage carries the system's GTK and WebKitGTK, which are LGPL, unchanged; the deb and the rpm depend on the distribution's packages, and Windows uses WebView2.

## Where things are

| Path                                         | Holds                                                                                                           |
| -------------------------------------------- | --------------------------------------------------------------------------------------------------------------- |
| `src/`                                       | The app's own page: the instance selector, the problem screen, and their words in `locales/`                    |
| `src-tauri/src/app.rs`                       | The window, the web views, the commands the page calls, downloads and the app's state                           |
| `src-tauri/src/instances.rs`                 | The instances, kept in the list shared with `kaeso` (`crates/kaeso-instances`); nothing else reads or writes it |
| `src-tauri/src/question.rs`                  | Questions with two answers, where a dismissed one is always a no                                                |
| `src-tauri/src/probe.rs`                     | The check that an address is Kaeso; `kaeso-instances` reads the address (`https`, `http` only for local ones)   |
| `src-tauri/src/policy.rs`                    | Which navigations and new windows stay in the app, open in the browser or start a sign-in                       |
| `src-tauri/src/shell.rs`, `shell.js`         | The bridge with the console                                                                                     |
| `src-tauri/src/sign_in.rs`                   | The browser sign-in: PKCE, the `state` check and the `kaeso://` callback                                        |
| `src-tauri/src/menu.rs`, `text.rs`           | The menu bar with each system's shortcuts, and the Rust side's words                                            |
| `src-tauri/src/layout.rs`                    | Which web view is in front, and the room under the menu bar that each one fills                                 |
| `src-tauri/src/settings.rs`, `downloads.rs`  | The window's frame and each instance's zoom, and where a download is saved                                      |
| `src-tauri/tauri.conf.json`, `capabilities/` | The bundle's settings and what the app's own page may call; an instance's page gets only `shell_post`           |
| `scripts/starts.sh`                          | CI's check that the installed app shows its window                                                              |

## Rules

1. **Native chrome, one codebase.** The title bar, the menu bar and dialogs are the system's own. A difference between Windows and Linux is a `Platform` case or a `cfg`, never a second implementation; menu items and shortcuts follow each system's conventions (`Exit` on Windows, `Quit` with Ctrl+Q on Linux).
2. **The instances live behind `instances.rs`.** Everything else asks `InstanceStore`. The list is the `instances.json` that the `kaeso` command also uses, read and written only through `crates/kaeso-instances` (lock, read, change, rename; unknown fields kept), and the app looks at it twice a second. The file's format is a contract with the command and the app for Mac ([instance list](../docs/content/en/cli/instance-list.md)); never change it here alone. `current` belongs to the command: the app sets it only when none is set and clears it with the instance it names. An instance that leaves the list, here or through the command, loses its data folder and its zoom; removing one here also forgets the command's stored sign-in. A file that is newer, broken or unreadable is left alone and costs no data.
3. **Every visible word in English, German and Simplified Chinese**, in `src/locales/<language>.json`, which the page and the Rust side both read. Whole sentences with placeholders, never fragments; German says „Sie“; the [glossary](https://docs.kaeso.app/development/translations) holds the words. The tests fail on a key that is missing in one language.
4. **Tests on both sides**, asserting on what a person sees or what the app does: Vitest and Testing Library for the page, with the coverage thresholds in `vitest.config.ts`, and unit tests beside the Rust code. Inject the clock and a temporary folder; no sleeps, no network.
5. **Never hold a lock across a call that shows something.** Opening an instance, rebuilding the menu and sending a snapshot each take the state's locks themselves; take what you need out of a lock, release it, then call them.
6. **Comments follow the root rule**: only a reason the code can't say, such as a WebKitGTK quirk or a security invariant.
7. **A visible change shows itself**: pictures before and after, from a build of the commit the branch leaves `origin/dev` at and one of the branch, on Windows or Linux, in light and dark ([pictures](../../AGENTS.md#pictures)).

## The bridge with the console

The app and the console talk only through the bridge, the same one as the app for Mac ([`apps/desktop/AGENTS.md`](../desktop/AGENTS.md)). Its halves here are `src-tauri/src/shell.rs` with `shell.js`, and `apps/console/src/shell/desktop.ts`; change them in the same pull request, with tests on both sides.

Before the page's own code runs, the app injects `shell.js` into the main frame of every page of an instance. It sets `data-shell` on `<html>` to `windows` or `linux` and defines a frozen `window.kaesoShell` with `platform` (the same value), `post(msg)` and, in a copy that updates itself, `updates`: `{ automatic, version }`, the update choice and the app's version. There is no `appearance`: the window has the system's title bar and no sidebar material, so the console shows neither the Mac's title bar room nor its sidebar settings. The app tells the page about changes with a `kaeso:shell` `CustomEvent` on `window`: `toggle-sidebar`, from the View menu, `sign-in-code`, with `code` and `verifier`, and `updates`, with `automatic` and `version`, when the choice changes in any instance and after every page load, since a web view keeps the script it was made with. The app sends `sign-in-code` and `updates` only to a page of the instance's own origin, and the event's script checks `window.location.origin` again in the page (`shell::at_instance`), since a navigation can commit between the app's check and the script.

| `type`              | Fields                                | Accepted from            |
| ------------------- | ------------------------------------- | ------------------------ |
| `theme`             | `value`: `light`, `dark` or none      | The instance             |
| `switch-instance`   |                                       | The instance, main frame |
| `browser-sign-in`   | `recent`: `true` for a recent sign-in | The instance, main frame |
| `open-link`         | `url`: an `http`, `https` or `mailto` | The instance, main frame |
| `updates`           | `automatic`: `true` or `false`        | The instance, main frame |
| `check-for-updates` |                                       | The instance, main frame |

Only the instance's own pages reach `shell_post` at all: the app gives each instance's web view a capability for its origin alone (`shell::bridge_pattern`, a URL pattern with the host's special characters escaped, so an IPv6 address works), and Tauri checks the page's address before the command runs. An identity provider's page therefore can't color the window here, unlike in the app for Mac. Everything that steers the app also needs the main frame (`ShellMessage::needs_instance_origin`). Never widen that rule for a new message.

Sign-in through the browser works as in the app for Mac, with the default browser in place of `ASWebAuthenticationSession`: the app opens `/sign-in/app#challenge=…&state=…`, the browser comes back through a `kaeso://` link that the system hands to the running app, the app checks `state` in constant time and loads `/sign-in/app-callback#code=…&verifier=…` in the instance's own web view. A recent sign-in adds `recent=1` and comes back as a `sign-in-code` event instead of a navigation.

`shell.js` finds the sidebar's buttons by markup that `@logicplanes/kaeso-ui` renders: `[data-frame-nav]`, which says whether the sidebar stands beside the page (an older console has none; there it is the window's width), `[data-sidebar-root] [data-sidebar-collapse]`, `[data-sidebar-expand]` and `[data-phone-bar] button[aria-haspopup="dialog"]`, and `[data-theme]` on `<html>`. When the library renames one, change `shell.js` in the same pull request.

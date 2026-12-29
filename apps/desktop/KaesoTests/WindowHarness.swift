import AppKit
import Network
import WebKit
import XCTest
@testable import Kaeso

// The real main window, its menu bar and its pages, with a stand-in console loaded from a string so nothing reaches the network.
@MainActor
final class WindowHarness {
    let suite: DefaultsSuite
    let store: InstanceStore
    let appearance: AppearanceSettings
    let updates: UpdateChoice?
    let controller: MainWindowController
    let commands: AppCommands
    let pasteboard = NSPasteboard(name: NSPasteboard.Name("app.kaeso.desktop.tests.\(UUID().uuidString)"))
    let findPasteboard = NSPasteboard(name: NSPasteboard.Name("app.kaeso.desktop.tests.find.\(UUID().uuidString)"))
    private(set) var opened: [URL] = []
    private(set) var printed: [NSPrintOperation] = []
    private(set) var instanceMenu: InstanceMenu!
    private(set) var bar: NSMenu!
    private var previousMenu: NSMenu?
    var html: (Instance) -> String = { FakeConsole.html(title: $0.name) }
    // The Mac the tests run on may have Reduce Motion on, as the ones in CI do; the card moves or stands still as the test says.
    var reducesMotion = false {
        didSet {
            NSWorkspace.shared.notificationCenter.post(name: NSWorkspace.accessibilityDisplayOptionsDidChangeNotification, object: nil)
            // The window tells its pages in the main queue's next turn.
            var told = false
            DispatchQueue.main.async { told = true }
            settle { told }
        }
    }

    var window: NSWindow { controller.window! }

    // A suite another harness used stands for the same app launched again, so the instances it saved come back with it.
    init(
        style: SidebarStyle = .translucent,
        size: NSSize = NSSize(width: 1320, height: 860),
        names: [String] = ["Northwind", "Contoso", "Fabrikam"],
        suite: DefaultsSuite = DefaultsSuite(),
        updatesItself: Bool = false
    ) {
        self.suite = suite
        let defaults = suite.defaults
        store = InstanceStore(defaults: defaults)
        for name in names {
            store.add(url: URL(string: "https://\(name.lowercased()).example.com")!, name: name)
        }
        appearance = AppearanceSettings(defaults: defaults, reduceTransparency: { false })
        appearance.sidebar = style
        let source = PageSource()
        updates = updatesItself ? UpdateChoice(defaults: defaults, version: "9.4.2") : nil
        let commands = AppCommands()
        self.commands = commands
        controller = MainWindowController(
            store: store, appearance: appearance, updates: updates, checkForUpdates: { commands.updateChecks += 1 }, defaults: defaults
        ) { instance, geometry, shell, choice, defaults, start in
            WindowHarness.refuseNetwork(WKWebsiteDataStore(forIdentifier: instance.id))
            let page = InstancePage(
                instance: instance, geometry: geometry, appearance: shell, updates: choice, methods: AuthMethodsReader { _ in throw URLError(.cannotFindHost) }, defaults: defaults
            )
            page.announce = { _ in }
            // Another app's window over this one would stop the page's animations.
            page.webView.setValue(false, forKey: "windowOcclusionDetectionEnabled")
            WindowHarness.refuseNetwork(page.webView.configuration.websiteDataStore)
            page.webView.stopLoading()
            page.webView.loadHTMLString(source.html(instance), baseURL: start ?? instance.url)
            return page
        }
        source.html = { [unowned self] in self.html($0) }
        controller.reducesMotion = { [unowned self] in self.reducesMotion }
        controller.openURL = { [unowned self] in self.opened.append($0) }
        controller.pasteboard = pasteboard
        controller.findPasteboard = findPasteboard
        controller.runPrint = { [unowned self] operation, _ in self.printed.append(operation) }
        // Hosted tests can't make a window key or main without taking the keyboard from whoever is using the Mac.
        controller.isInFront = { _ in true }
        controller.bringForward = { $0.orderFront(nil) }
        controller.onSwitchInstance = { [unowned self] in self.commands.switches += 1 }
        // WebKit lays out and animates only a page whose window is on screen; this one is, but nobody sees it or clicks it.
        window.alphaValue = 0
        window.ignoresMouseEvents = true
        window.orderFront(nil)
        resize(to: size)
    }

    // Loads that would leave the Mac, such as a reload of the instance's address, go to a proxy that refuses them at once.
    static func refuseNetwork(_ store: WKWebsiteDataStore) {
        store.proxyConfigurations = [ProxyConfiguration(httpCONNECTProxy: .hostPort(host: "127.0.0.1", port: 9))]
    }

    func resize(to size: NSSize) {
        var frame = window.frame
        frame.origin.y += frame.height - size.height
        frame.size = size
        window.setFrame(frame, display: true)
        window.contentView?.layoutSubtreeIfNeeded()
    }

    func installMenuBar() {
        instanceMenu = InstanceMenu(store: store, locals: LocalInstances(store: store, host: LocalHost(commands: NoCommands())), window: controller)
        instanceMenu.current = { [unowned self] in self.controller.currentPage?.instance.id }
        instanceMenu.open = { [unowned self] id in self.commands.openedInstances.append(id); self.controller.show(id) }
        bar = MainMenu.build(app: commands, window: controller, instances: instanceMenu.menu)
        // AppKit moves shortcuts to the keys of the keyboard layout in use; the presses here are a US keyboard's on every Mac.
        func keepUSKeys(_ menu: NSMenu) {
            for item in menu.items {
                item.allowsAutomaticKeyEquivalentLocalization = false
                if let submenu = item.submenu { keepUSKeys(submenu) }
            }
        }
        keepUSKeys(bar)
        previousMenu = NSApp.mainMenu
        NSApp.mainMenu = bar
    }

    func tearDown(keepingDefaults: Bool = false) async {
        if bar != nil { NSApp.mainMenu = previousMenu }
        window.orderOut(nil)
        for id in store.instances.map(\.id) {
            try? await WKWebsiteDataStore.remove(forIdentifier: id)
        }
        pasteboard.releaseGlobally()
        findPasteboard.releaseGlobally()
        if !keepingDefaults { suite.remove() }
    }

    @discardableResult
    func show(_ index: Int = 0, until mode: InstancePage.Mode = .console, file: StaticString = #filePath, line: UInt = #line) -> InstancePage {
        let instance = store.instances[index]
        controller.show(instance.id)
        let page = controller.currentPage!
        settle { page.mode == mode && !page.webView.isLoading }
        XCTAssertEqual(page.mode, mode, "\(instance.name) never showed as \(mode)", file: file, line: line)
        rest()
        window.contentView?.layoutSubtreeIfNeeded()
        return page
    }

    // Until the card stands in its place, for the window and for its page.
    func rest() {
        settle { controller.glide?.isOver(at: CACurrentMediaTime()) != false && string("String(document.documentElement.hasAttribute('data-shell-moving'))") == "false" }
    }

    func settle(seconds: TimeInterval = 5, _ done: () -> Bool) {
        let deadline = Date.now.addingTimeInterval(seconds)
        while !done(), Date.now < deadline {
            RunLoop.main.run(until: .now.addingTimeInterval(0.01))
        }
    }

    @discardableResult
    func evaluate(_ script: String, in page: InstancePage? = nil, webView: WKWebView? = nil) -> Any? {
        let webView = webView ?? (page ?? controller.currentPage!).webView
        var result: Any?
        var finished = false
        webView.evaluateJavaScript(script) { value, _ in
            result = value
            finished = true
        }
        settle { finished }
        return result
    }

    func string(_ script: String, in webView: WKWebView? = nil) -> String { evaluate(script, webView: webView) as? String ?? "" }

    // The view AppKit hands a click or the pointer to, found from the window's frame view as the window server's events are.
    func hit(_ point: NSPoint) -> NSView? {
        window.contentView?.superview?.hitTest(point)
    }

    func titlebarButton(_ action: Selector) -> TitlebarButton {
        window.contentView!.superview!.firstDescendant { ($0 as? TitlebarButton)?.action == action } as! TitlebarButton
    }

    // The title bar as AppKit laid it out for the window buttons.
    var titlebar: TitlebarMetrics { TitlebarMetrics.read(from: window)! }

    // A frame in points from the window's top-left corner, as the Accessibility frames of other apps are read.
    func fromTop(_ view: NSView, _ rect: NSRect? = nil) -> NSRect {
        let frame = view.convert(rect ?? view.bounds, to: nil)
        return NSRect(x: frame.minX, y: window.frame.height - frame.maxY, width: frame.width, height: frame.height)
    }

    func center(of view: NSView) -> NSPoint {
        view.convert(NSPoint(x: view.bounds.midX, y: view.bounds.midY), to: nil)
    }

    // A click the way the window server delivers one: the press goes through the window, the release waits in the queue.
    func click(at point: NSPoint) {
        NSApp.postEvent(mouse(.leftMouseUp, at: point), atStart: false)
        window.sendEvent(mouse(.leftMouseDown, at: point))
        // A control that ignored the press, such as a disabled one, leaves the release for the next click to find.
        while NSApp.nextEvent(matching: .leftMouseUp, until: .now, inMode: .default, dequeue: true) != nil {}
    }

    // An event made in the test carries no keyboard layout, and without one AppKit doesn't tell ⇧⌘R from ⌘R; shortcuts with
    // Shift are found by their key and modifiers, as a real press would find them, and performed through their menu.
    @discardableResult
    func press(_ characters: String, _ modifiers: NSEvent.ModifierFlags = [.command]) -> Bool {
        guard modifiers.contains(.shift), let item = item(for: characters, modifiers), let menu = item.menu else {
            return bar.performKeyEquivalent(with: Keys.event(characters, modifiers, window: window))
        }
        menu.update()
        guard item.isEnabled else { return true }
        menu.performActionForItem(at: menu.index(of: item))
        return true
    }

    func item(for key: String, _ modifiers: NSEvent.ModifierFlags) -> NSMenuItem? {
        func search(_ menu: NSMenu) -> NSMenuItem? {
            menu.update()
            for item in menu.items {
                let mask = item.keyEquivalentModifierMask.intersection([.command, .shift, .option, .control])
                let wanted = key == "?" ? modifiers.subtracting(.shift) : modifiers
                if item.keyEquivalent == key, mask == wanted { return item }
                if let submenu = item.submenu, let found = search(submenu) { return found }
            }
            return nil
        }
        return search(bar)
    }

    func mouse(_ type: NSEvent.EventType, at point: NSPoint, clicks: Int = 1) -> NSEvent {
        NSEvent.mouseEvent(
            with: type, location: point, modifierFlags: [], timestamp: ProcessInfo.processInfo.systemUptime,
            windowNumber: window.windowNumber, context: nil, eventNumber: 0, clickCount: clicks, pressure: type == .leftMouseDown ? 1 : 0
        )!
    }

    // The menu items a press reached, read from the notification NSMenu sends with every action it performs.
    func sent(by perform: () -> Void) -> [String] {
        var titles: [String] = []
        let token = NotificationCenter.default.addObserver(forName: NSMenu.didSendActionNotification, object: nil, queue: nil) { note in
            let title = (note.userInfo?["MenuItem"] as? NSMenuItem)?.title ?? ""
            MainActor.assumeIsolated { titles.append(title) }
        }
        perform()
        NotificationCenter.default.removeObserver(token)
        return titles
    }
}

// Key presses as a US keyboard makes them, so a shortcut is found by its key code as well as its character.
enum Keys {
    static let up = String(Character(UnicodeScalar(NSUpArrowFunctionKey)!))
    static let down = String(Character(UnicodeScalar(NSDownArrowFunctionKey)!))
    static let escape = "\u{1B}"
    static let enter = "\r"

    private static let codes: [String: UInt16] = [
        "a": 0, "s": 1, "d": 2, "f": 3, "h": 4, "g": 5, "z": 6, "x": 7, "c": 8, "v": 9, "b": 11, "q": 12, "w": 13, "e": 14,
        "r": 15, "y": 16, "t": 17, "1": 18, "2": 19, "3": 20, "4": 21, "6": 22, "5": 23, "=": 24, "+": 24, "9": 25, "7": 26,
        "-": 27, "8": 28, "0": 29, "]": 30, "o": 31, "u": 32, "[": 33, "i": 34, "p": 35, "\r": 36, "l": 37, "j": 38, "k": 40,
        ";": 41, ",": 43, "/": 44, "?": 44, "n": 45, "m": 46, ".": 47, "\u{1B}": 53, up: 126, down: 125,
    ]

    @MainActor
    static func event(_ characters: String, _ modifiers: NSEvent.ModifierFlags, window: NSWindow?) -> NSEvent {
        var flags = modifiers
        if characters == up || characters == down { flags.insert([.numericPad, .function]) }
        return NSEvent.keyEvent(
            with: .keyDown, location: .zero, modifierFlags: flags, timestamp: ProcessInfo.processInfo.systemUptime,
            windowNumber: window?.windowNumber ?? 0, context: nil, characters: characters, charactersIgnoringModifiers: characters,
            isARepeat: false, keyCode: codes[characters] ?? 0
        )!
    }
}

@MainActor
final class PageSource {
    var html: (Instance) -> String = { _ in "" }
}

// Takes a control's action in place of its real target, to see which command a click sends.
@MainActor
final class ActionRecorder: NSObject {
    private(set) var actions: [String] = []

    @objc func goBack(_ sender: Any?) { actions.append("back") }
    @objc func goForward(_ sender: Any?) { actions.append("forward") }
}

// Stands in for the app delegate's commands, recording what the menu bar asked for.
@MainActor
final class AppCommands: NSObject {
    var switches = 0
    var adds = 0
    var updateChecks = 0
    var help = 0
    var openedInstances: [UUID] = []

    @objc func showInstanceSelector(_ sender: Any?) { switches += 1 }
    @objc func addInstance(_ sender: Any?) { adds += 1 }
    @objc func openDocumentation(_ sender: Any?) { help += 1 }
    @objc func openRepository(_ sender: Any?) {}
    @objc func showAbout(_ sender: Any?) {}
}

// The parts of the console's markup the app relies on, as @logicplanes/kaeso-ui renders them.
enum FakeConsole {
    static let header = "<header><button data-sidebar-expand>Expand</button><h1>Overview</h1></header>"
    static let text = "<p>Requests, tokens and cost. Find me in the console, and find me here.</p>"

    static func html(title: String, theme: String = "light", console: Bool = true, rail: Bool = false, header: String = header, content: String = text) -> String {
        """
        <!doctype html>
        <html data-theme="\(theme)"><head><title>\(title)</title><style>
        :root { --k-bg-panel: rgb(255, 255, 255); --k-line: rgb(0 0 0 / 0.1); --k-rail-width: 52px; }
        body { margin: 0; font: 13px -apple-system; }
        [data-app-frame="screen"] { display: flex; height: 100vh; overflow: hidden; }
        .sidebar-motion { width: 248px; flex: none; }
        .sidebar-motion[data-collapsed]:not(:has([data-sidebar-rail])) { width: 0; overflow: hidden; }
        .sidebar-motion:has([data-sidebar-rail]) { width: calc(var(--k-rail-width) + 248px); height: 100%; }
        .sidebar-motion[data-collapsed]:has([data-sidebar-rail]) { width: calc(var(--k-rail-width) + 0px); }
        .sidebar-motion:has([data-sidebar-rail]) nav { display: flex; width: 100%; height: 100%; }
        [data-sidebar-rail] { box-sizing: border-box; width: var(--k-rail-width); flex: none; display: flex; flex-direction: column; }
        [data-sidebar-rail] div { display: flex; flex-direction: column; align-items: center; }
        [data-sidebar-rail] > div:first-child { flex: 1; min-height: 0; padding: 16px 0 8px; overflow-y: auto; }
        [data-sidebar-rail] span { flex: none; height: 1px; }
        .size-24 { width: 24px; height: 24px; }
        [data-sidebar-rail] button { width: 36px; height: 36px; padding: 0; }
        [data-sidebar-panel] { display: flex; flex: 1; min-width: 0; margin: 8px 0; overflow: hidden; }
        [data-sidebar-panel][data-panel-over] { overflow: visible; }
        [data-sidebar-panel] > div { width: 100%; }
        [data-panel-hidden] > div { width: 248px; flex: none; }
        .sidebar-motion:has([data-panel-over]) { position: relative; z-index: 30; }
        [data-sidebar-head] { display: flex; align-items: center; height: 52px; padding: 0 8px; box-sizing: border-box; }
        [data-sidebar-head] b { flex: 1; min-width: 0; }
        [data-sidebar-follows] { flex: 1; background: rgb(255, 255, 255); }
        [data-sidebar-root] > div:first-child:not([data-sidebar-rail]) { margin-top: 8px; height: 52px; }
        [data-sidebar-root] > div:has([data-row-end]) { display: flex; align-items: center; justify-content: flex-end; }
        [data-row-end] { width: 14px; height: 14px; margin-right: 8px; }
        [data-sidebar-follows] { position: relative; display: flex; flex-direction: column; margin: 8px 8px 8px 0; overflow: hidden; border-radius: 14px; }
        [data-sidebar-follows] > header { display: flex; flex: none; align-items: center; height: 52px; padding: 0 24px; }
        h1 { margin: 0; font-size: 17px; line-height: 24px; }
        [data-frame-body] { flex: 1; min-height: 0; overflow-y: auto; }
        [data-phone-bar] { display: none; }
        @media (max-width: 1023px) {
          [data-app-frame]:not([data-frame-nav]) { flex-direction: column; }
          [data-app-frame]:not([data-frame-nav]) > .sidebar-motion { display: none; }
          [data-app-frame]:not([data-frame-nav]) > [data-sidebar-follows] { margin: 0; border-radius: 0; }
          [data-app-frame]:not([data-frame-nav]) > [data-phone-bar] { display: block; }
          [data-phone-bar] > div { margin-top: 8px; height: 52px; display: flex; align-items: center; justify-content: space-between; padding: 0 16px; }
        }
        </style></head><body>
        \(console ? frame(rail, header, content) : "<main><h1>Sign in</h1><p>Find me on the sign-in page</p></main>")
        <script>
        window.seen = [];
        for (const type of ["mousemove", "mousedown", "mouseup"]) {
          document.addEventListener(type, (e) => seen.push(type + " " + e.clientX + " " + e.clientY), true);
        }
        // Under 960px the panel beside a rail is hidden and only comes over the page; docked again, it is as it was left.
        const column = document.querySelector(".sidebar-motion"), panel = document.querySelector("[data-sidebar-panel]"), short = matchMedia("(max-width: 959px)");
        let hides = !!column && column.hasAttribute("data-collapsed"), over = false;
        const lay = () => {
          if (!column) return;
          const hidden = hides || (!!panel && short.matches);
          over = over && short.matches;
          column.toggleAttribute("data-collapsed", hidden);
          if (panel) panel.toggleAttribute("data-panel-hidden", hidden), panel.toggleAttribute("data-panel-over", over);
          column.querySelector("[data-sidebar-collapse]").setAttribute("aria-expanded", !hidden || over);
        };
        short.addEventListener("change", lay);
        lay();
        document.addEventListener("click", (e) => {
          const narrow = panel && short.matches;
          if (e.target.closest("[data-sidebar-collapse]")) narrow ? (over = false) : (hides = !hides);
          if (e.target.closest("[data-sidebar-expand]")) narrow ? (over = true) : (hides = false);
          const was = column && column.offsetWidth;
          lay();
          // Pressed with a pointer, the page is laid out for its new width and slides there, as the library lets it.
          if (e.detail && panel && was !== column.offsetWidth) {
            const page = document.querySelector("[data-sidebar-follows]"), pages = panel.firstElementChild, going = pages.getAnimations(), hidden = column.hasAttribute("data-collapsed");
            const from = going.length ? new DOMMatrixReadOnly(getComputedStyle(pages).transform).m41 : hidden ? 0 : -248;
            for (const one of [...page.getAnimations(), ...going]) one.cancel();
            page.animate([{ transform: `translateX(${was - column.offsetWidth}px)` }, { transform: "translateX(0)" }], 60000);
            column.setAttribute("data-sliding", "");
            pages.animate([{ transform: `translateX(${from}px)` }, { transform: `translateX(${hidden ? -248 : 0}px)` }], 60000).onfinish = () => column.removeAttribute("data-sliding");
          }
          if (e.target.closest("[data-phone-bar] button")) document.documentElement.toggleAttribute("data-menu-open");
        });
        </script>
        </body></html>
        """
    }

    // One column that collapses to nothing, its first row a switcher with its chevron at the end, and since then a rail of the
    // console's areas that stays beside a panel that hides.
    private static let sidebar = "<div><button data-sidebar-collapse>Collapse</button><i data-row-end></i></div><p>Overview</p>"
    private static let railed = "<div data-sidebar-rail><div><div><button data-place><i class=\"size-24\"></i></button></div><span aria-hidden=\"true\"></span><div><button data-area=\"project\" aria-current=\"true\">P</button></div></div><div><button data-person>A</button></div></div><section data-sidebar-panel><div><div><div data-sidebar-head><b>Northwind</b><button data-sidebar-collapse>Collapse</button></div><p data-first-row style=\"margin: 0; height: 30px\">Overview</p></div></div></section>"

    private static func frame(_ rail: Bool, _ header: String, _ content: String) -> String {
        """
        <div data-app-frame="screen"\(rail ? " data-frame-nav=\"sidebar\"" : "")>
          <div class="sidebar-motion"><nav data-sidebar-root>\(rail ? railed : sidebar)</nav></div>
          <div data-phone-bar><div><a href="/">KAESO</a><span><button data-search>Search</button><button aria-haspopup="dialog">Menu</button></span></div></div>
          <main data-sidebar-follows>
            \(header)
            <div data-frame-body>\(content)</div>
          </main>
        </div>
        """
    }
}

extension NSView {
    func firstDescendant(where matches: (NSView) -> Bool) -> NSView? {
        for child in subviews {
            if matches(child) { return child }
            if let found = child.firstDescendant(where: matches) { return found }
        }
        return nil
    }
}

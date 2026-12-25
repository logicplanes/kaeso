import AppKit

@MainActor
final class AppDelegate: NSObject, NSApplicationDelegate, NSMenuItemValidation {
    private let store = InstanceStore()
    private let appearance = AppearanceSettings()
    private let updates = Updates()
    private lazy var selectorModel = SelectorModel(store: store)
    // The windows exist from applicationDidFinishLaunching on; the Dock can ask for its menu or a reopen before that.
    private var main: MainWindowController?
    private var selector: SelectorWindowController?
    private var instanceMenu: InstanceMenu?
    private let launched = Date()
    private var relaunch: Relaunch?
    private var lastUsed: String?
    private var activations: (any NSObjectProtocol)?

    func applicationDidFinishLaunching(_ notification: Notification) {
        let main = MainWindowController(store: store, appearance: appearance, updates: updates.choice, checkForUpdates: { [updates] in updates.checkForUpdates() })
        self.main = main
        let instanceMenu = InstanceMenu(store: store, window: main)
        self.instanceMenu = instanceMenu
        instanceMenu.current = { [weak self] in self?.currentInstance }
        instanceMenu.open = { [weak self] id in self?.open(id) }
        NSApp.mainMenu = MainMenu.build(app: self, window: main, instances: instanceMenu.menu, updater: updates.controller)
        updates.quiet.isBusy = { [weak self] in await self?.main?.isBusy() ?? false }
        updates.quiet.prepare = { [weak self] in self?.prepareForRelaunch() }
        main.onSwitchInstance = { [weak self] in self?.showSelector() }
        main.onOpenInstance = { [weak self] id in self?.open(id) }
        selectorModel.open = { [weak self] id in self?.open(id) }
        let selector = SelectorWindowController(model: selectorModel, store: store)
        self.selector = selector
        selector.onDismiss = { [weak self] in self?.selectorDismissed() }
        watchActivations()
        let now = Date()
        let note = Relaunch.take(at: now, from: .standard)
        if note == nil { main.forgetRelaunch() }
        relaunch = note.flatMap { Relaunch.isUntouched(since: $0.at, at: now, idle: QuietInstaller.secondsSinceInput()) ? $0 : nil }
        let look = relaunch?.look
        switch store.location {
        case .instance(let id): open(id, showing: look != .closed)
        case .selector: if look != .closed { showSelector() }
        }
        switch look {
        case .minimized: (store.current == nil ? selector.window : main.window)?.miniaturize(nil)
        case .hidden: NSApp.hide(nil)
        case .shown, .closed, nil: break
        }
        if NSApp.isActive { settleAfterRelaunch() }
    }

    // Someone using the app makes what an update saved for a relaunch that didn't come stale.
    func applicationDidBecomeActive(_ notification: Notification) {
        settleAfterRelaunch()
        Relaunch.forget(in: .standard)
        main?.forgetRelaunch()
    }

    private func watchActivations() {
        activated(NSWorkspace.shared.frontmostApplication)
        activations = NSWorkspace.shared.notificationCenter.addObserver(forName: NSWorkspace.didActivateApplicationNotification, object: nil, queue: .main) { [weak self] note in
            let app = note.userInfo?[NSWorkspace.applicationUserInfoKey] as? NSRunningApplication
            MainActor.assumeIsolated { self?.activated(app) }
        }
    }

    private func activated(_ app: NSRunningApplication?) {
        guard let app else { return }
        lastUsed = Relaunch.lastUsed(after: lastUsed, activated: app.bundleIdentifier, regular: app.activationPolicy == .regular, isSelf: app == .current)
    }

    private func prepareForRelaunch() {
        guard let main, let selector else { return }
        main.prepareForRelaunch()
        let window = store.current == nil ? selector.window : main.window
        Relaunch.remember(Relaunch(look: .of(appHidden: NSApp.isHidden, window: window), at: Date(), front: lastUsed), in: .standard)
    }

    // Sparkle opens the relaunched app in front, which unhides it too. With nobody at the Mac that was no one choosing the
    // app, so a hidden app hides again and the app used last gets the keyboard back.
    private func settleAfterRelaunch() {
        guard let relaunch else { return }
        self.relaunch = nil
        guard Relaunch.isUntouched(since: launched, at: Date(), idle: QuietInstaller.secondsSinceInput()) else { return }
        if let front = relaunch.front, let app = NSRunningApplication.runningApplications(withBundleIdentifier: front).first {
            NSApp.yieldActivation(to: app)
            _ = app.activate(from: .current, options: [])
        }
        // Hiding first would let AppKit pick the next app in front itself.
        if relaunch.look == .hidden { NSApp.hide(nil) }
    }

    func applicationShouldHandleReopen(_ sender: NSApplication, hasVisibleWindows flag: Bool) -> Bool {
        guard !flag else { return true }
        if case .instance(let id) = store.location { open(id) } else { showSelector() }
        return true
    }

    func applicationShouldTerminateAfterLastWindowClosed(_ sender: NSApplication) -> Bool { false }

    func applicationSupportsSecureRestorableState(_ app: NSApplication) -> Bool { true }

    private func open(_ id: UUID, showing: Bool = true) {
        guard let main, let selector else { return }
        guard store[id] != nil else { return showSelector() }
        main.show(id)
        selector.hide()
        guard showing else { return }
        main.showWindow(nil)
        main.window?.makeKeyAndOrderFront(nil)
    }

    private func showSelector() {
        guard let main, let selector else { return }
        let from = main.isShowingInstance ? main.window?.frame : nil
        selectorModel.prepare(returnTo: from == nil ? nil : store.current?.id)
        store.showSelector()
        selector.present(over: from, look: from == nil ? nil : main.window?.appearance)
    }

    private func selectorDismissed() {
        if let id = selectorModel.returnTo, store[id] != nil { open(id) }
    }

    private var currentInstance: UUID? { main?.isShowingInstance == true ? store.current?.id : nil }

    func applicationDockMenu(_ sender: NSApplication) -> NSMenu? {
        let menu = NSMenu()
        let current = currentInstance
        for instance in store.instances {
            let item = NSMenuItem(title: instance.name, action: #selector(openInstance(_:)), keyEquivalent: "")
            item.representedObject = instance.id
            item.target = self
            item.state = instance.id == current ? .on : .off
            menu.addItem(item)
        }
        if !store.instances.isEmpty { menu.addItem(.separator()) }
        let switcher = NSMenuItem(title: String(localized: "Switch Instance…"), action: #selector(showInstanceSelector(_:)), keyEquivalent: "")
        switcher.target = self
        menu.addItem(switcher)
        return menu
    }

    func validateMenuItem(_ item: NSMenuItem) -> Bool { main != nil }

    @objc func openInstance(_ sender: NSMenuItem) {
        guard let id = sender.representedObject as? UUID else { return }
        open(id)
    }

    @objc func showInstanceSelector(_ sender: Any?) {
        guard let selector else { return }
        if selector.isShown { return selector.present(over: nil) }
        showSelector()
    }

    @objc func addInstance(_ sender: Any?) {
        showInstanceSelector(sender)
    }

    @objc func openDocumentation(_ sender: Any?) {
        NSWorkspace.shared.open(Self.documentation)
    }

    @objc func openRepository(_ sender: Any?) {
        NSWorkspace.shared.open(Self.repository)
    }

    static let documentation = URL(link: "https://docs.kaeso.app/console/desktop-app")
    static let repository = URL(link: "https://github.com/logicplanes/kaeso")

    @objc func showAbout(_ sender: Any?) {
        NSApp.orderFrontStandardAboutPanel(options: [.credits: Self.aboutCredits])
    }

    static var aboutCredits: NSAttributedString {
        aboutCredits(String(localized: "The desktop app for Kaeso, the open-source AI gateway."))
    }

    static func aboutCredits(_ text: String) -> NSAttributedString {
        let paragraph = NSMutableParagraphStyle()
        paragraph.alignment = .center
        // The centered credits wrap in the narrow About window; without pushing a word down, the last line held one word alone.
        paragraph.lineBreakStrategy = .pushOut
        return NSAttributedString(
            string: text,
            attributes: [.font: NSFont.systemFont(ofSize: 11), .foregroundColor: NSColor.secondaryLabelColor, .paragraphStyle: paragraph]
        )
    }
}

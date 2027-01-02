import AppKit
import Combine

@MainActor
final class AppDelegate: NSObject, NSApplicationDelegate, NSMenuItemValidation {
    private let store = InstanceStore()
    private let appearance = AppearanceSettings()
    private let updates = Updates()
    private lazy var locals = LocalInstances(store: store, host: LocalHost(commands: Helper()))
    private lazy var selectorModel = SelectorModel(store: store, locals: locals)
    private lazy var localUpdates = LocalUpdates(store: store, host: locals.host)
    private let notifications = NotificationCentre()
    private var dock: AnyCancellable?
    private lazy var logs = LogWindows(host: locals.host)
    private lazy var quitting = Quitting(host: locals.host) { [store] question in
        let name = question.work.name
        return question.alert(called: store.instance(of: name)?.name ?? name.title).runModal() == .alertFirstButtonReturn
    }
    private var beforeSetup: UUID?
    private var looking: Task<Void, Never>?
    private var waitsForLocals = false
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
        main.locals = locals
        let instanceMenu = InstanceMenu(store: store, locals: locals, window: main)
        instanceMenu.app = self
        self.instanceMenu = instanceMenu
        instanceMenu.current = { [weak self] in self?.currentInstance }
        instanceMenu.open = { [weak self] id in self?.open(id) }
        NSApp.mainMenu = MainMenu.build(app: self, window: main, instances: instanceMenu.menu, updater: updates.controller)
        updates.quiet.isBusy = { [weak self] in
            guard let self, locals.host.works.isEmpty else { return true }
            return await main.isBusy()
        }
        localUpdates.quiet.isBusy = { await main.isBusy() }
        updates.quiet.prepare = { [weak self] in self?.prepareForRelaunch() }
        main.onSwitchInstance = { [weak self] in self?.showSelector() }
        main.onOpenInstance = { [weak self] id in self?.open(id) }
        selectorModel.open = { [weak self] id in self?.open(id) }
        let selector = SelectorWindowController(model: selectorModel, store: store)
        self.selector = selector
        selector.onDismiss = { [weak self] in self?.selectorDismissed() }
        joinLocals()
        watchActivations()
        let now = Date()
        let note = Relaunch.take(at: now, from: .standard)
        if note == nil { main.forgetRelaunch() }
        relaunch = note.flatMap { Relaunch.isUntouched(since: $0.at, at: now, idle: QuietInstaller.secondsSinceInput()) ? $0 : nil }
        let look = relaunch?.look
        let asBefore = { [store] in
            switch look {
            case .minimized: (store.current == nil ? selector.window : main.window)?.miniaturize(nil)
            case .hidden: NSApp.hide(nil)
            case .shown, .closed, nil: break
            }
        }
        lookForLocals()
        switch store.location {
        case .instance(let id):
            open(id, showing: look != .closed, starting: false)
            asBefore()
        case .selector: if look != .closed { showSelector(then: asBefore) }
        }
        if NSApp.isActive { settleAfterRelaunch() }
    }

    // Someone using the app makes what an update saved for a relaunch that didn't come stale.
    func applicationDidBecomeActive(_ notification: Notification) {
        settleAfterRelaunch()
        Relaunch.forget(in: .standard)
        main?.forgetRelaunch()
        lookForLocals()
    }

    private func joinLocals() {
        // Behind the instance list a console can open without anybody choosing it, and the next launch still begins with the list.
        locals.show = { [weak self] place in self?.show(place, remembered: self?.selector?.isShown != true) }
        locals.shown = { [weak self] in self?.main?.shownInstance }
        locals.showsSetup = { [weak self] in self?.main?.local == .setUp }
        locals.halted = { [weak self] in self?.main?.haltedInstall }
        locals.showLogs = { [weak self] instance in
            if let name = instance.install { self?.showLogs(of: name, called: instance.name) }
        }
        let notices = LocalNotices(board: notifications)
        notices.isSeen = { [weak self] name in self?.isSeen(name) ?? false }
        locals.notices = notices
        notifications.open = { [weak self] name in self?.openInstall(name) }
        notifications.attend()
        dock = locals.host.$works.sink { DockTile.shared.show($0.values.lazy.compactMap(\.dock).first, from: .locals) }
        locals.confirmDelete = { [weak self] instance, delete in self?.confirmDelete(instance, then: delete) }
        locals.confirmServers = { [weak self] instance, restarts, allow in
            guard let window = self?.questionWindow else { return }
            ServersQuestion.alert(instance.name, restarts: restarts).beginSheetModal(for: window) { answer in
                MainActor.assumeIsolated {
                    if answer == .alertFirstButtonReturn { allow() }
                }
            }
        }
        locals.nothingDeleted = { [weak self] instance in
            guard let window = self?.questionWindow else { return }
            DeletePrompt.nothingDeleted(instance.name).beginSheetModal(for: window)
        }
        locals.forget = { [weak self] instance in self?.forget(instance) }
        locals.setup.leave = { [weak self] in self?.leaveSetup() }
        locals.setup.connect = { [weak self] url in self?.selectorModel.add(url) }
        locals.setup.showLogs = { [weak self] name in self?.showLogs(of: name, called: name.title) }
        selectorModel.setUpHere = { [weak self] in self?.setUpLocal(nil) }
    }

    private func lookForLocals() {
        guard main != nil, looking == nil else { return }
        looking = Task {
            await locals.host.look()
            looking = nil
        }
    }

    private func show(_ place: LocalInstances.Place, remembered: Bool = true) {
        guard let main else { return }
        switch place {
        case .setUp: main.show(.setUp)
        case .install(let id): main.show(.install(id), remembered: remembered)
        case .console(let id, let setup): main.show(id, setup: setup, remembered: remembered)
        }
    }

    @objc func setUpLocal(_ sender: Any?) {
        guard let main, let selector else { return }
        if main.local != .setUp { beforeSetup = store.current?.id ?? selectorModel.returnTo }
        show(.setUp)
        selector.hide()
        main.showWindow(nil)
        main.window?.makeKeyAndOrderFront(nil)
        Task { await locals.setup.prepare() }
    }

    private func isSeen(_ name: InstallName) -> Bool {
        guard NSApp.isActive, let main, let window = main.window, window.isVisible, !window.isMiniaturized, window.isMainWindow else { return false }
        return main.local == .setUp ? locals.setup.current == name : main.shownInstance.flatMap { store[$0]?.install } == name
    }

    private func openInstall(_ name: InstallName) {
        NSApp.activate()
        if let instance = store.instance(of: name) { return open(instance.id, starting: false) }
        guard locals.setup.current == name else { return showSelector() }
        show(.setUp)
        selector?.hide()
        main?.showWindow(nil)
        main?.window?.makeKeyAndOrderFront(nil)
    }

    private func leaveSetup() {
        if let beforeSetup, store[beforeSetup] != nil { return open(beforeSetup, starting: false) }
        main?.window?.orderOut(nil)
        showSelector()
    }

    private func showLogs(of name: InstallName, called title: String) {
        let window = logs.window(of: name, called: title)
        window.showWindow(nil)
        window.window?.makeKeyAndOrderFront(nil)
    }

    private var questionWindow: NSWindow? { selector?.isShown == true ? selector?.window : main?.window }

    private func confirmDelete(_ instance: Instance, then delete: @escaping @MainActor () -> Void) {
        guard let name = instance.install, let window = questionWindow else { return }
        DeletePrompt(instance.name, name: name).ask(over: window, then: delete)
    }

    private func forget(_ instance: Instance) {
        let shown = main?.shownInstance == instance.id
        instance.install.map(logs.close)
        selectorModel.remove(instance)
        guard shown, !quitting.isUnderWay else { return }
        main?.window?.orderOut(nil)
        showSelector()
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
        if case .instance(let id) = store.location { open(id, starting: false) } else if main?.local == .setUp { main?.showWindow(nil) } else { showSelector() }
        return true
    }

    func applicationShouldTerminateAfterLastWindowClosed(_ sender: NSApplication) -> Bool { false }

    // Without the app nothing goes on: its helper ends with it, and the command with the helper.
    func applicationShouldTerminate(_ sender: NSApplication) -> NSApplication.TerminateReply {
        quitting.answer { sender.reply(toApplicationShouldTerminate: $0) }
    }

    func applicationSupportsSecureRestorableState(_ app: NSApplication) -> Bool { true }

    // Choosing a stopped install starts it. The one the app was left with only says that it is stopped: opening the app
    // shouldn't start Docker and its machine unasked.
    private func open(_ id: UUID, showing: Bool = true, starting: Bool = true) {
        guard let main, let selector else { return }
        guard store[id] != nil else { return showSelector() }
        let wasClosed = RelaunchLook.of(appHidden: NSApp.isHidden, window: main.window) == .closed
        show(locals.place(for: id, starting: starting))
        selector.hide()
        guard showing else { return }
        main.showWindow(nil)
        main.window?.makeKeyAndOrderFront(nil)
        if wasClosed { main.currentPage?.opened() }
    }

    // Before the first instance the list asks how to begin. A Kaeso that is on this Mac already answers that, so the question
    // waits until it is known whether there is one.
    private func showSelector(then done: @escaping () -> Void = {}) {
        guard store.instances.isEmpty, !locals.host.hasListed else {
            presentSelector()
            return done()
        }
        guard !waitsForLocals else { return }
        waitsForLocals = true
        Task {
            await locals.host.firstList()
            waitsForLocals = false
            guard main?.isShowingInstance != true else { return }
            presentSelector()
            done()
        }
    }

    private func presentSelector() {
        guard let main, let selector else { return }
        let from = main.isShowingInstance ? main.window?.frame : nil
        selectorModel.prepare(returnTo: from == nil ? nil : store.current?.id, overWindow: from != nil)
        lookForLocals()
        store.showSelector()
        selector.present(over: from, look: from == nil ? nil : main.window?.appearance)
    }

    private func selectorDismissed() {
        if let id = selectorModel.returnTo, store[id] != nil { return open(id, starting: false) }
        if main?.isShowingInstance == true { main?.window?.makeKeyAndOrderFront(nil) }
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
            if let name = instance.install, #available(macOS 14.4, *) { item.subtitle = locals.status(of: name).text }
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

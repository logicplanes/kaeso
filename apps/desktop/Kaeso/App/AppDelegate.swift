import AppKit

@MainActor
final class AppDelegate: NSObject, NSApplicationDelegate, NSMenuItemValidation, NSMenuDelegate {
    private let store = InstanceStore()
    private let appearance = AppearanceSettings()
    private lazy var selectorModel = SelectorModel(store: store)
    private var main: MainWindowController!
    private var selector: SelectorWindowController!
    private let instancesMenu = NSMenu(title: String(localized: "Instance"))

    func applicationDidFinishLaunching(_ notification: Notification) {
        instancesMenu.delegate = self
        NSApp.mainMenu = MainMenu.build(target: self, instances: instancesMenu)
        main = MainWindowController(store: store, appearance: appearance)
        main.onSwitchInstance = { [weak self] in self?.showSelector() }
        selectorModel.open = { [weak self] id in self?.open(id) }
        selector = SelectorWindowController(model: selectorModel, store: store)
        selector.onDismiss = { [weak self] in self?.selectorDismissed() }
        switch store.location {
        case .instance(let id): open(id)
        case .selector: showSelector()
        }
    }

    func applicationShouldHandleReopen(_ sender: NSApplication, hasVisibleWindows flag: Bool) -> Bool {
        guard !flag else { return true }
        if case .instance(let id) = store.location { open(id) } else { showSelector() }
        return true
    }

    func applicationShouldTerminateAfterLastWindowClosed(_ sender: NSApplication) -> Bool { false }

    func applicationSupportsSecureRestorableState(_ app: NSApplication) -> Bool { true }

    private func open(_ id: UUID) {
        guard store[id] != nil else { return showSelector() }
        main.show(id)
        selector.hide()
        main.showWindow(nil)
        main.window?.makeKeyAndOrderFront(nil)
    }

    private func showSelector() {
        let from = main.isShowingInstance ? main.window?.frame : nil
        selectorModel.prepare(returnTo: from == nil ? nil : store.current?.id)
        store.showSelector()
        selector.present(over: from)
    }

    private func selectorDismissed() {
        if let id = selectorModel.returnTo, store[id] != nil { open(id) }
    }

    func applicationDockMenu(_ sender: NSApplication) -> NSMenu? {
        let menu = NSMenu()
        let current = main.isShowingInstance ? store.current?.id : nil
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

    func menuNeedsUpdate(_ menu: NSMenu) {
        guard menu === instancesMenu else { return }
        menu.removeAllItems()
        let current = main.isShowingInstance ? store.current?.id : nil
        for (index, instance) in store.instances.enumerated() {
            let item = NSMenuItem(title: instance.name, action: #selector(openInstance(_:)), keyEquivalent: index < 9 ? "\(index + 1)" : "")
            item.representedObject = instance.id
            item.target = self
            item.state = instance.id == current ? .on : .off
            if let detail = instance.detail { item.toolTip = detail }
            menu.addItem(item)
        }
        if !store.instances.isEmpty { menu.addItem(.separator()) }
        menu.addItem(MainMenu.item(String(localized: "Open in Browser"), #selector(openInBrowser(_:)), "o", [.command, .option], target: self))
        menu.addItem(MainMenu.item(String(localized: "Copy Address"), #selector(copyAddress(_:)), "c", [.command, .shift, .option], target: self))
    }

    func validateMenuItem(_ item: NSMenuItem) -> Bool {
        guard let main else { return false }
        switch item.action {
        case #selector(openInstance(_:)), #selector(showInstanceSelector(_:)), #selector(addInstance(_:)): return true
        default: return main.validate(item)
        }
    }

    @objc func openInstance(_ sender: NSMenuItem) {
        guard let id = sender.representedObject as? UUID else { return }
        open(id)
    }

    @objc func showInstanceSelector(_ sender: Any?) {
        if selector.isShown { return selector.present(over: nil) }
        showSelector()
    }

    @objc func addInstance(_ sender: Any?) {
        showInstanceSelector(sender)
    }

    @objc func openInBrowser(_ sender: Any?) { main.openInBrowser(sender) }
    @objc func copyAddress(_ sender: Any?) { main.copyAddress(sender) }
    @objc func toggleSidebar(_ sender: Any?) { main.toggleSidebar(sender) }
    @objc func goBack(_ sender: Any?) { main.goBack(sender) }
    @objc func goForward(_ sender: Any?) { main.goForward(sender) }
    @objc func reloadPage(_ sender: Any?) { main.reloadPage(sender) }
    @objc func reloadPageFromOrigin(_ sender: Any?) { main.reloadPageFromOrigin(sender) }
    @objc func zoomIn(_ sender: Any?) { main.zoomIn(sender) }
    @objc func zoomOut(_ sender: Any?) { main.zoomOut(sender) }
    @objc func actualSize(_ sender: Any?) { main.actualSize(sender) }

    @objc func openDocumentation(_ sender: Any?) {
        NSWorkspace.shared.open(URL(string: "https://docs.kaeso.app/console/desktop-app")!)
    }

    @objc func openRepository(_ sender: Any?) {
        NSWorkspace.shared.open(URL(string: "https://github.com/logicplanes/kaeso")!)
    }

    @objc func showAbout(_ sender: Any?) {
        NSApp.orderFrontStandardAboutPanel(options: [
            .credits: NSAttributedString(
                string: String(localized: "The desktop app for Kaeso, the open-source AI gateway."),
                attributes: [.font: NSFont.systemFont(ofSize: 11), .foregroundColor: NSColor.secondaryLabelColor]
            ),
        ])
    }
}

import AppKit
import Combine

@MainActor
final class InstanceMenu: NSObject, NSMenuDelegate {
    let menu = NSMenu(title: String(localized: "Instance"))
    var current: () -> UUID? = { nil }
    var open: (UUID) -> Void = { _ in }
    private let store: InstanceStore
    private weak var window: AnyObject?
    private var subscription: AnyCancellable?

    init(store: InstanceStore, window: AnyObject) {
        self.store = store
        self.window = window
        super.init()
        menu.delegate = self
        // AppKit looks for ⌃⌘1–⌃⌘9 among the items already there, so the menu can't wait to be opened before it fills.
        rebuild(store.instances)
        subscription = store.$instances.dropFirst().sink { [weak self] list in self?.rebuild(list) }
    }

    func menuNeedsUpdate(_ menu: NSMenu) {
        rebuild(store.instances)
    }

    private func rebuild(_ instances: [Instance]) {
        menu.removeAllItems()
        let current = current()
        for (index, instance) in instances.enumerated() {
            let item = NSMenuItem(title: instance.name, action: #selector(openInstance(_:)), keyEquivalent: index < 9 ? "\(index + 1)" : "")
            item.keyEquivalentModifierMask = [.command, .control]
            item.representedObject = instance.id
            item.target = self
            item.state = instance.id == current ? .on : .off
            item.toolTip = instance.detail
            menu.addItem(item)
        }
        if !instances.isEmpty { menu.addItem(.separator()) }
        menu.addItem(MainMenu.item(String(localized: "Open in Browser"), #selector(MainWindowController.openInBrowser(_:)), "o", [.command, .option], target: window))
        menu.addItem(MainMenu.item(String(localized: "Copy Address"), #selector(MainWindowController.copyAddress(_:)), "c", [.command, .shift, .option], target: window))
    }

    @objc func openInstance(_ sender: NSMenuItem) {
        guard let id = sender.representedObject as? UUID else { return }
        open(id)
    }
}

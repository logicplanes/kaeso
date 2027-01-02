import AppKit
import Combine

@MainActor
final class InstanceMenu: NSObject, NSMenuDelegate {
    let menu = NSMenu(title: String(localized: "Instance"))
    var current: () -> UUID? = { nil }
    var open: (UUID) -> Void = { _ in }
    weak var app: AnyObject?
    private let store: InstanceStore
    private let locals: LocalInstances
    private weak var window: AnyObject?
    private var subscription: AnyCancellable?

    init(store: InstanceStore, locals: LocalInstances, window: AnyObject) {
        self.store = store
        self.locals = locals
        self.window = window
        super.init()
        menu.delegate = self
        // AppKit looks for ⌘1–⌘9 among the items already there, so the menu can't wait to be opened before it fills.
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
            item.representedObject = instance.id
            item.target = self
            item.state = instance.id == current ? .on : .off
            item.toolTip = instance.detail
            menu.addItem(item)
        }
        if !instances.isEmpty { menu.addItem(.separator()) }
        menu.addItem(MainMenu.item(String(localized: "Open in Browser"), #selector(MainWindowController.openInBrowser(_:)), "o", [.command, .option], target: window))
        menu.addItem(MainMenu.item(String(localized: "Copy Address"), #selector(MainWindowController.copyAddress(_:)), "c", [.command, .shift, .option], target: window))
        if let instance = instances.first(where: { $0.id == current }) {
            for group in locals.commands(for: instance) {
                menu.addItem(.separator())
                for command in group {
                    let item = LocalCommandItem(command) { [weak self] in self?.locals.perform(command, on: instance) }
                    item.state = locals.isOn(command, for: instance) == true ? .on : .off
                    menu.addItem(item)
                }
            }
        }
        menu.addItem(.separator())
        menu.addItem(MainMenu.item(String(localized: "New Kaeso on this Mac…"), #selector(AppDelegate.setUpLocal(_:)), "", target: app))
    }

    @objc func openInstance(_ sender: NSMenuItem) {
        guard let id = sender.representedObject as? UUID else { return }
        open(id)
    }
}

private final class LocalCommandItem: NSMenuItem {
    private let perform: @MainActor () -> Void

    init(_ command: LocalCommand, perform: @escaping @MainActor () -> Void) {
        self.perform = perform
        // A menu dims what has no action.
        super.init(title: command.title, action: command.canBeChosen ? #selector(run) : nil, keyEquivalent: "")
        target = self
        if #available(macOS 14.4, *) { subtitle = command.remark } else { toolTip = command.remark }
    }

    @available(*, unavailable)
    required init(coder: NSCoder) { fatalError("init(coder:) is not used") }

    @MainActor @objc private func run() { perform() }
}

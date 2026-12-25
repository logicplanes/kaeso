import AppKit
import WebKit

// WebKit's context menu is a browser's: it offers new windows the app doesn't have. A link opens in the person's browser
// instead, and items that would open an image or a frame in a window of its own go.
enum ContextMenu {
    static let openLink = "WKMenuItemIdentifierOpenLinkInNewWindow"
    static let windowItems: Set<String> = [
        "WKMenuItemIdentifierOpenImageInNewWindow",
        "WKMenuItemIdentifierOpenMediaInNewWindow",
        "WKMenuItemIdentifierOpenFrameInNewWindow",
    ]

    @MainActor
    static func adapt(_ menu: NSMenu, openLink retarget: (NSMenuItem) -> Void) {
        for item in menu.items {
            let id = item.identifier?.rawValue ?? ""
            if windowItems.contains(id) {
                menu.removeItem(item)
            } else if id == openLink {
                item.title = String(localized: "Open Link in Browser")
                retarget(item)
            }
        }
        var previousWasSeparator = true
        for item in menu.items {
            if item.isSeparatorItem && previousWasSeparator { menu.removeItem(item) } else { previousWasSeparator = item.isSeparatorItem }
        }
        if menu.items.last?.isSeparatorItem == true { menu.removeItem(at: menu.numberOfItems - 1) }
    }
}

extension ShellWebView {
    override func willOpenMenu(_ menu: NSMenu, with event: NSEvent) {
        super.willOpenMenu(menu, with: event)
        ContextMenu.adapt(menu) { item in
            item.representedObject = MenuForward(target: item.target, action: item.action)
            item.target = self
            item.action = #selector(openLinkInBrowser(_:))
        }
    }

    // WebKit opens the link through the page's new-window request, which then goes to the browser instead of a window here.
    @objc func openLinkInBrowser(_ sender: NSMenuItem) {
        guard let forward = sender.representedObject as? MenuForward, let action = forward.action else { return }
        opensNextWindowInBrowser = true
        NSApp.sendAction(action, to: forward.target, from: sender)
        Task { [weak self] in
            try? await Task.sleep(for: .seconds(1))
            self?.opensNextWindowInBrowser = false
        }
    }
}

final class MenuForward: NSObject {
    weak var target: AnyObject?
    let action: Selector?

    init(target: AnyObject?, action: Selector?) {
        self.target = target
        self.action = action
    }
}

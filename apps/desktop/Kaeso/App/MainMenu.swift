import AppKit

@MainActor
enum MainMenu {
    static func item(_ title: String, _ action: Selector?, _ key: String = "", _ modifiers: NSEvent.ModifierFlags = [.command], target: AnyObject? = nil) -> NSMenuItem {
        let item = NSMenuItem(title: title, action: action, keyEquivalent: key)
        item.keyEquivalentModifierMask = modifiers
        item.target = target
        return item
    }

    static func build(target: AnyObject, instances: NSMenu) -> NSMenu {
        let bar = NSMenu()

        let app = NSMenu()
        app.addItem(item(String(localized: "About Kaeso"), #selector(AppDelegate.showAbout(_:)), target: target))
        app.addItem(.separator())
        let services = NSMenu()
        let servicesItem = item(String(localized: "Services"), nil)
        servicesItem.submenu = services
        NSApp.servicesMenu = services
        app.addItem(servicesItem)
        app.addItem(.separator())
        app.addItem(item(String(localized: "Hide Kaeso"), #selector(NSApplication.hide(_:)), "h"))
        app.addItem(item(String(localized: "Hide Others"), #selector(NSApplication.hideOtherApplications(_:)), "h", [.command, .option]))
        app.addItem(item(String(localized: "Show All"), #selector(NSApplication.unhideAllApplications(_:))))
        app.addItem(.separator())
        app.addItem(item(String(localized: "Quit Kaeso"), #selector(NSApplication.terminate(_:)), "q"))
        add(app, titled: "Kaeso", to: bar)

        let file = NSMenu(title: String(localized: "File"))
        file.addItem(item(String(localized: "Add Instance…"), #selector(AppDelegate.addInstance(_:)), "n", [.command, .shift], target: target))
        file.addItem(item(String(localized: "Switch Instance…"), #selector(AppDelegate.showInstanceSelector(_:)), "o", [.command, .shift], target: target))
        file.addItem(.separator())
        file.addItem(item(String(localized: "Close Window"), #selector(NSWindow.performClose(_:)), "w"))
        add(file, to: bar)

        let edit = NSMenu(title: String(localized: "Edit"))
        edit.addItem(item(String(localized: "Undo"), Selector(("undo:")), "z"))
        edit.addItem(item(String(localized: "Redo"), Selector(("redo:")), "z", [.command, .shift]))
        edit.addItem(.separator())
        edit.addItem(item(String(localized: "Cut"), #selector(NSText.cut(_:)), "x"))
        edit.addItem(item(String(localized: "Copy"), #selector(NSText.copy(_:)), "c"))
        edit.addItem(item(String(localized: "Paste"), #selector(NSText.paste(_:)), "v"))
        edit.addItem(item(String(localized: "Paste and Match Style"), #selector(NSTextView.pasteAsPlainText(_:)), "v", [.command, .shift, .option]))
        edit.addItem(item(String(localized: "Delete"), #selector(NSText.delete(_:))))
        edit.addItem(item(String(localized: "Select All"), #selector(NSText.selectAll(_:)), "a"))
        add(edit, to: bar)

        let view = NSMenu(title: String(localized: "View"))
        view.addItem(item(String(localized: "Show Sidebar"), #selector(AppDelegate.toggleSidebar(_:)), "s", [.command, .control], target: target))
        view.addItem(.separator())
        view.addItem(item(String(localized: "Reload Page"), #selector(AppDelegate.reloadPage(_:)), "r", target: target))
        view.addItem(item(String(localized: "Reload from the Instance"), #selector(AppDelegate.reloadPageFromOrigin(_:)), "r", [.command, .shift], target: target))
        view.addItem(.separator())
        view.addItem(item(String(localized: "Actual Size"), #selector(AppDelegate.actualSize(_:)), "0", target: target))
        view.addItem(item(String(localized: "Zoom In"), #selector(AppDelegate.zoomIn(_:)), "+", target: target))
        view.addItem(item(String(localized: "Zoom Out"), #selector(AppDelegate.zoomOut(_:)), "-", target: target))
        view.addItem(.separator())
        view.addItem(item(String(localized: "Enter Full Screen"), #selector(NSWindow.toggleFullScreen(_:)), "f", [.command, .control]))
        add(view, to: bar)

        let go = NSMenu(title: String(localized: "Go"))
        go.addItem(item(String(localized: "Back"), #selector(AppDelegate.goBack(_:)), "[", target: target))
        go.addItem(item(String(localized: "Forward"), #selector(AppDelegate.goForward(_:)), "]", target: target))
        add(go, to: bar)

        add(instances, to: bar)

        let window = NSMenu(title: String(localized: "Window"))
        window.addItem(item(String(localized: "Minimize"), #selector(NSWindow.performMiniaturize(_:)), "m"))
        window.addItem(item(String(localized: "Zoom"), #selector(NSWindow.performZoom(_:))))
        window.addItem(.separator())
        window.addItem(item(String(localized: "Bring All to Front"), #selector(NSApplication.arrangeInFront(_:))))
        NSApp.windowsMenu = window
        add(window, to: bar)

        let help = NSMenu(title: String(localized: "Help"))
        help.addItem(item(String(localized: "Kaeso Desktop Help"), #selector(AppDelegate.openDocumentation(_:)), "?", target: target))
        help.addItem(item(String(localized: "Kaeso on GitHub"), #selector(AppDelegate.openRepository(_:)), target: target))
        NSApp.helpMenu = help
        add(help, to: bar)

        return bar
    }

    private static func add(_ menu: NSMenu, titled title: String? = nil, to bar: NSMenu) {
        let item = NSMenuItem(title: title ?? menu.title, action: nil, keyEquivalent: "")
        item.submenu = menu
        bar.addItem(item)
    }
}

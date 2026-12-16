import AppKit
import Sparkle

@MainActor
enum MainMenu {
    static func item(_ title: String, _ action: Selector?, _ key: String = "", _ modifiers: NSEvent.ModifierFlags = [.command], target: AnyObject? = nil) -> NSMenuItem {
        let item = NSMenuItem(title: title, action: action, keyEquivalent: key)
        item.keyEquivalentModifierMask = modifiers
        item.target = target
        return item
    }

    // Commands for the app go to the app delegate and commands for the page to the window, so both work whatever holds the
    // focus; editing commands go to whatever holds it.
    static func build(app: AnyObject, window: AnyObject, instances: NSMenu, updater: AnyObject? = nil) -> NSMenu {
        let bar = NSMenu()
        add(appMenu(app, window, updater), titled: "Kaeso", to: bar)
        add(fileMenu(app, window), to: bar)
        add(editMenu(window), to: bar)
        add(viewMenu(window), to: bar)
        add(historyMenu(window), to: bar)
        add(instances, to: bar)
        add(windowMenu(window), to: bar)
        add(helpMenu(app), to: bar)
        return bar
    }

    private static func appMenu(_ app: AnyObject, _ window: AnyObject, _ updater: AnyObject?) -> NSMenu {
        let menu = NSMenu(title: "Kaeso")
        menu.addItem(item(String(localized: "About Kaeso"), #selector(AppDelegate.showAbout(_:)), target: app))
        if let updater {
            menu.addItem(item(String(localized: "Check for Updates…"), #selector(SPUStandardUpdaterController.checkForUpdates(_:)), target: updater))
        }
        menu.addItem(.separator())
        menu.addItem(item(String(localized: "Settings…"), #selector(MainWindowController.openSettings(_:)), ",", target: window))
        menu.addItem(.separator())
        let services = NSMenu(title: String(localized: "Services"))
        let servicesItem = item(String(localized: "Services"), nil)
        servicesItem.submenu = services
        NSApp.servicesMenu = services
        menu.addItem(servicesItem)
        menu.addItem(.separator())
        menu.addItem(item(String(localized: "Hide Kaeso"), #selector(NSApplication.hide(_:)), "h"))
        menu.addItem(item(String(localized: "Hide Others"), #selector(NSApplication.hideOtherApplications(_:)), "h", [.command, .option]))
        menu.addItem(item(String(localized: "Show All"), #selector(NSApplication.unhideAllApplications(_:))))
        menu.addItem(.separator())
        menu.addItem(item(String(localized: "Quit Kaeso"), #selector(NSApplication.terminate(_:)), "q"))
        return menu
    }

    private static func fileMenu(_ app: AnyObject, _ window: AnyObject) -> NSMenu {
        let menu = NSMenu(title: String(localized: "File"))
        menu.addItem(item(String(localized: "Add Instance…"), #selector(AppDelegate.addInstance(_:)), "n", [.command, .shift], target: app))
        menu.addItem(item(String(localized: "Switch Instance…"), #selector(AppDelegate.showInstanceSelector(_:)), "o", [.command, .shift], target: app))
        menu.addItem(item(String(localized: "New Tab"), #selector(MainWindowController.newTab(_:)), "t", target: window))
        menu.addItem(.separator())
        menu.addItem(item(String(localized: "Close Tab"), #selector(MainWindowController.closeTab(_:)), "w", target: window))
        menu.addItem(item(String(localized: "Close Window"), #selector(NSWindow.performClose(_:)), "w", [.command, .shift]))
        menu.addItem(item(String(localized: "Reopen Last Closed Tab"), #selector(MainWindowController.reopenClosedTab(_:)), "t", [.command, .shift], target: window))
        menu.addItem(.separator())
        menu.addItem(item(String(localized: "Print…"), #selector(MainWindowController.printPage(_:)), "p", target: window))
        return menu
    }

    private static func editMenu(_ window: AnyObject) -> NSMenu {
        let menu = NSMenu(title: String(localized: "Edit"))
        menu.addItem(item(String(localized: "Undo"), Selector(("undo:")), "z"))
        menu.addItem(item(String(localized: "Redo"), Selector(("redo:")), "z", [.command, .shift]))
        menu.addItem(.separator())
        menu.addItem(item(String(localized: "Cut"), #selector(NSText.cut(_:)), "x"))
        menu.addItem(item(String(localized: "Copy"), #selector(NSText.copy(_:)), "c"))
        menu.addItem(item(String(localized: "Paste"), #selector(NSText.paste(_:)), "v"))
        menu.addItem(item(String(localized: "Paste and Match Style"), #selector(NSTextView.pasteAsPlainText(_:)), "v", [.command, .shift, .option]))
        menu.addItem(item(String(localized: "Delete"), #selector(NSText.delete(_:))))
        menu.addItem(item(String(localized: "Select All"), #selector(NSText.selectAll(_:)), "a"))
        menu.addItem(.separator())
        menu.addItem(submenu(String(localized: "Find"), [
            item(String(localized: "Find…"), #selector(MainWindowController.showFind(_:)), "f", target: window),
            item(String(localized: "Find Next"), #selector(MainWindowController.findNext(_:)), "g", target: window),
            item(String(localized: "Find Previous"), #selector(MainWindowController.findPrevious(_:)), "g", [.command, .shift], target: window),
            item(String(localized: "Use Selection for Find"), #selector(MainWindowController.useSelectionForFind(_:)), "e", target: window),
        ]))
        menu.addItem(submenu(String(localized: "Spelling and Grammar"), [
            item(String(localized: "Show Spelling and Grammar"), #selector(NSText.showGuessPanel(_:)), ":"),
            item(String(localized: "Check Document Now"), #selector(NSText.checkSpelling(_:)), ";"),
            .separator(),
            item(String(localized: "Check Spelling While Typing"), #selector(NSTextView.toggleContinuousSpellChecking(_:))),
            item(String(localized: "Check Grammar With Spelling"), #selector(NSTextView.toggleGrammarChecking(_:))),
            item(String(localized: "Correct Spelling Automatically"), #selector(NSTextView.toggleAutomaticSpellingCorrection(_:))),
        ]))
        menu.addItem(submenu(String(localized: "Substitutions"), [
            item(String(localized: "Show Substitutions"), #selector(NSTextView.orderFrontSubstitutionsPanel(_:))),
            .separator(),
            item(String(localized: "Smart Copy/Paste"), #selector(NSTextView.toggleSmartInsertDelete(_:))),
            item(String(localized: "Smart Quotes"), #selector(NSTextView.toggleAutomaticQuoteSubstitution(_:))),
            item(String(localized: "Smart Dashes"), #selector(NSTextView.toggleAutomaticDashSubstitution(_:))),
            item(String(localized: "Smart Links"), #selector(NSTextView.toggleAutomaticLinkDetection(_:))),
            item(String(localized: "Text Replacement"), #selector(NSTextView.toggleAutomaticTextReplacement(_:))),
        ]))
        menu.addItem(submenu(String(localized: "Transformations"), [
            item(String(localized: "Make Upper Case"), #selector(NSResponder.uppercaseWord(_:))),
            item(String(localized: "Make Lower Case"), #selector(NSResponder.lowercaseWord(_:))),
            item(String(localized: "Capitalize"), #selector(NSResponder.capitalizeWord(_:))),
        ]))
        menu.addItem(submenu(String(localized: "Speech"), [
            item(String(localized: "Start Speaking"), #selector(NSTextView.startSpeaking(_:))),
            item(String(localized: "Stop Speaking"), #selector(NSTextView.stopSpeaking(_:))),
        ]))
        return menu
    }

    private static func viewMenu(_ window: AnyObject) -> NSMenu {
        let menu = NSMenu(title: String(localized: "View"))
        menu.addItem(item(String(localized: "Show Sidebar"), #selector(MainWindowController.toggleSidebar(_:)), "s", [.command, .control], target: window))
        menu.addItem(.separator())
        menu.addItem(item(String(localized: "Actual Size"), #selector(MainWindowController.actualSize(_:)), "0", target: window))
        menu.addItem(item(String(localized: "Zoom In"), #selector(MainWindowController.zoomIn(_:)), "+", target: window))
        // ⌘+ needs Shift on most keyboards; Safari takes ⌘= for it too, without showing a second item.
        let zoomInWithoutShift = item(String(localized: "Zoom In"), #selector(MainWindowController.zoomIn(_:)), "=", target: window)
        zoomInWithoutShift.isHidden = true
        zoomInWithoutShift.allowsKeyEquivalentWhenHidden = true
        menu.addItem(zoomInWithoutShift)
        menu.addItem(item(String(localized: "Zoom Out"), #selector(MainWindowController.zoomOut(_:)), "-", target: window))
        menu.addItem(.separator())
        menu.addItem(item(String(localized: "Enter Full Screen"), #selector(NSWindow.toggleFullScreen(_:)), "f", [.command, .control]))
        return menu
    }

    private static func historyMenu(_ window: AnyObject) -> NSMenu {
        let menu = NSMenu(title: String(localized: "History"))
        menu.addItem(item(String(localized: "Back"), #selector(MainWindowController.goBack(_:)), "[", target: window))
        menu.addItem(item(String(localized: "Forward"), #selector(MainWindowController.goForward(_:)), "]", target: window))
        menu.addItem(.separator())
        menu.addItem(item(String(localized: "Reload Page"), #selector(MainWindowController.reloadPage(_:)), "r", target: window))
        menu.addItem(item(String(localized: "Reload from the Instance"), #selector(MainWindowController.reloadPageFromOrigin(_:)), "r", [.command, .shift], target: window))
        return menu
    }

    private static func windowMenu(_ window: AnyObject) -> NSMenu {
        let menu = NSMenu(title: String(localized: "Window"))
        menu.addItem(item(String(localized: "Minimize"), #selector(NSWindow.performMiniaturize(_:)), "m"))
        menu.addItem(item(String(localized: "Zoom"), #selector(NSWindow.performZoom(_:))))
        menu.addItem(.separator())
        menu.addItem(item(String(localized: "Show Previous Tab"), #selector(MainWindowController.showPreviousTab(_:)), "\t", [.control, .shift], target: window))
        menu.addItem(item(String(localized: "Show Next Tab"), #selector(MainWindowController.showNextTab(_:)), "\t", [.control], target: window))
        // ⌘1 to ⌘8 show a tab by its place and ⌘9 the last one, as in Safari, without an item of their own in the menu.
        for number in 1...9 {
            let tab = item(String(localized: "Show Tab \(number)"), #selector(MainWindowController.showTab(_:)), "\(number)", target: window)
            tab.tag = number
            tab.isHidden = true
            tab.allowsKeyEquivalentWhenHidden = true
            menu.addItem(tab)
        }
        menu.addItem(.separator())
        menu.addItem(item(String(localized: "Bring All to Front"), #selector(NSApplication.arrangeInFront(_:))))
        NSApp.windowsMenu = menu
        return menu
    }

    private static func helpMenu(_ app: AnyObject) -> NSMenu {
        let menu = NSMenu(title: String(localized: "Help"))
        menu.addItem(item(String(localized: "Kaeso Help"), #selector(AppDelegate.openDocumentation(_:)), "?", target: app))
        menu.addItem(item(String(localized: "Kaeso on GitHub"), #selector(AppDelegate.openRepository(_:)), target: app))
        NSApp.helpMenu = menu
        return menu
    }

    private static func submenu(_ title: String, _ items: [NSMenuItem]) -> NSMenuItem {
        let menu = NSMenu(title: title)
        items.forEach(menu.addItem)
        let parent = item(title, nil)
        parent.submenu = menu
        return parent
    }

    private static func add(_ menu: NSMenu, titled title: String? = nil, to bar: NSMenu) {
        let item = NSMenuItem(title: title ?? menu.title, action: nil, keyEquivalent: "")
        item.submenu = menu
        bar.addItem(item)
    }
}

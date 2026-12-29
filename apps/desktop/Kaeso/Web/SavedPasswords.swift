import AppKit
import WebKit

// macOS adds AutoFill with its Passwords… command to the app's Edit menu, which puts what the person chooses there into the
// field they are in. The key in the sign-in page's fields runs that command, so nobody has to look for it. The app never
// learns what was chosen: macOS asks for Touch ID, shows the passwords and types into the page.
@MainActor
enum SavedPasswords {
    static let handlerName = "kaesoSavedPassword"
    // The page's own code reaches neither this world nor its handler, and a click it makes by script isn't trusted, so only a
    // person's press gets through. The second click of a double-click would open the passwords twice.
    static let world = WKContentWorld.world(name: "app.kaeso.desktop.saved-password")

    static func script(instance: URL) -> WKUserScript {
        let source = """
        (() => {
          if (!\(ShellScript.isOrigin(instance))) return;
          document.documentElement.setAttribute("data-shell-passwords", "");
          window.addEventListener("click", (e) => {
            if (e.isTrusted && e.detail < 2 && e.target instanceof Element && e.target.closest("[data-shell-password-key]")) window.webkit.messageHandlers.\(handlerName).postMessage(null);
          });
        })();
        """
        return WKUserScript(source: source, injectionTime: .atDocumentStart, forMainFrameOnly: true, in: world)
    }

    // The command has no public name, only the title AppKit gives it in the app's language. Where macOS has none, or another
    // title one day, nothing is found and the page shows no key. AppKit puts it into the Edit menu; Services, in the app's own
    // menu, hold other apps' commands, under any title.
    static let title = Bundle(for: NSMenu.self).localizedString(forKey: "Passwords…", value: nil, table: "InputManager")

    static func command(in bar: NSMenu?, titled title: String = title) -> NSMenuItem? {
        let menus = (bar?.items ?? []).compactMap(\.submenu)
        return find(plain(title), in: menus.first { $0.items.contains { $0.action == #selector(NSText.paste(_:)) } })
    }

    private static func find(_ title: String, in menu: NSMenu?) -> NSMenuItem? {
        for item in menu?.items ?? [] {
            if plain(item.title) == title, item.action != nil, !item.hasSubmenu { return item }
            if let found = find(title, in: item.submenu) { return found }
        }
        return nil
    }

    // A menu writes AppKit's no-break space, as in the German title, as a common one.
    private static func plain(_ title: String) -> String { title.replacingOccurrences(of: "\u{A0}", with: " ") }

    // Whether the command went out. Its isEnabled can't tell: for a web view AppKit enables it only while a menu is open. What
    // counts is looked at here instead, that the cursor is in a field of this view.
    static func choose(for view: NSView) -> Bool {
        guard let client = NSTextInputContext.current?.client, client === view,
              let command = command(in: NSApp.mainMenu), let action = command.action else { return false }
        return NSApp.sendAction(action, to: command.target, from: command)
    }
}

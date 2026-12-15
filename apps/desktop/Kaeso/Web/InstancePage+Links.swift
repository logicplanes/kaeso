import AppKit
import WebKit

enum BrowserLink {
    // A link the person ⌘-clicks, or clicks while it asks for a new window, goes to their browser, as in any Mac app that shows
    // web pages. Windows a page opens by script stay in the app: a provider's sign-in reports back to the page through them.
    static func opens(_ url: URL?, clickedLink: Bool, commandKey: Bool, newWindow: Bool, chosenFromMenu: Bool) -> Bool {
        guard let scheme = url?.scheme?.lowercased(), scheme == "http" || scheme == "https" else { return false }
        return chosenFromMenu || clickedLink && (commandKey || newWindow)
    }
}

enum TabLink {
    // WebKit numbers a navigation's mouse buttons as bits, the middle one 1 << 2, where AppKit counts it as 2; a right click
    // never follows a link, so either number means the middle button.
    static let middleButtons: Set<Int> = [2, 4]

    // ⌘-click and the middle button open a page of the instance in a tab behind the one in front, as in Safari; ⇧⌘ brings it
    // forward. Other sites go on to the browser.
    static func opens(_ url: URL?, instance: Instance, clickedLink: Bool, commandKey: Bool, button: Int) -> Bool {
        guard clickedLink, let url, instance.owns(url) else { return false }
        return commandKey || middleButtons.contains(button)
    }
}

extension InstancePage {
    func opensInTab(_ action: WKNavigationAction, newWindow: Bool = false) -> Bool {
        let chosenFromMenu = newWindow && webView.opensNextWindowInTab
        if newWindow { webView.opensNextWindowInTab = false }
        guard let url = action.request.url else { return false }
        if chosenFromMenu {
            // A tab holds only the instance's pages; another site's link goes to the browser, as its own item would send it.
            guard instance.owns(url) else {
                guard BrowserLink.opens(url, clickedLink: false, commandKey: false, newWindow: true, chosenFromMenu: true) else { return false }
                NSWorkspace.shared.open(url)
                return true
            }
        } else if !TabLink.opens(url, instance: instance, clickedLink: action.navigationType == .linkActivated,
                                 commandKey: action.modifierFlags.contains(.command), button: action.buttonNumber) {
            return false
        }
        return tabCommand("new", ["url": InstanceAddress.path(of: url), "inFront": !chosenFromMenu && action.modifierFlags.contains(.shift)])
    }

    func opensInBrowser(_ action: WKNavigationAction, newWindow: Bool) -> Bool {
        let chosenFromMenu = newWindow && webView.opensNextWindowInBrowser
        if newWindow { webView.opensNextWindowInBrowser = false }
        guard let url = action.request.url,
              BrowserLink.opens(url, clickedLink: action.navigationType == .linkActivated, commandKey: action.modifierFlags.contains(.command),
                                newWindow: newWindow, chosenFromMenu: chosenFromMenu)
        else { return false }
        NSWorkspace.shared.open(url)
        return true
    }

    // A page kept in the background has no window; its ask would be an app-wide dialog for a page nobody sees.
    func askBeforeOpening(_ url: URL) {
        guard let window else { return }
        Task { @MainActor in
            if await Dialogs.confirmOpening(url, in: window) { NSWorkspace.shared.open(url) }
        }
    }

    // The console's router follows history.pushState, so a page it already shows moves there without loading the console again;
    // a console that draws tabs moves its tab in front there.
    func show(path: String) {
        let destination = instance.url.appending(path: path)
        if historyCommand("open", ["url": destination.path(percentEncoded: true)]) { return }
        guard mode == .console, let url = webView.url, instance.owns(url) else {
            webView.load(URLRequest(url: destination))
            return
        }
        let script = """
        (() => {
          const index = ((history.state && history.state.__TSR_index) || 0) + 1;
          const key = Math.random().toString(36).slice(2, 10);
          history.pushState({ __TSR_index: index, key, __TSR_key: key }, "", \(ShellScript.literal(destination.path(percentEncoded: true))));
        })();
        """
        webView.evaluateJavaScript(script)
    }
}

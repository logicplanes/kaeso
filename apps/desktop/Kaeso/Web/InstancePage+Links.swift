import AppKit
import WebKit

enum BrowserLink {
    // A link the person clicks with ⌘ or the middle button, or while it asks for a new window, goes to their browser, as in any
    // Mac app that shows web pages. Windows a page opens by script stay in the app: a provider's sign-in reports back to the page through them.
    static func opens(_ url: URL?, clickedLink: Bool, commandKey: Bool, button: Int = 0, newWindow: Bool, chosenFromMenu: Bool) -> Bool {
        guard let scheme = url?.scheme?.lowercased(), scheme == "http" || scheme == "https" else { return false }
        return chosenFromMenu || clickedLink && (commandKey || middleButton.contains(button) || newWindow)
    }

    // WebKit's number for it, and on some versions of macOS its bit.
    private static let middleButton = [2, 4]
}

extension InstancePage {
    func opensInBrowser(_ action: WKNavigationAction, newWindow: Bool) -> Bool {
        let chosenFromMenu = newWindow && webView.opensNextWindowInBrowser
        if newWindow { webView.opensNextWindowInBrowser = false }
        guard let url = action.request.url,
              BrowserLink.opens(url, clickedLink: action.navigationType == .linkActivated, commandKey: action.modifierFlags.contains(.command), button: action.buttonNumber,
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

    // The console's router follows history.pushState, so a page it already shows moves there without loading the console again.
    func show(path: String) {
        let destination = instance.url.appending(path: path)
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

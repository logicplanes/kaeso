import AppKit
import WebKit

@MainActor
final class PopupWindowController: NSWindowController, NSWindowDelegate, WKUIDelegate, WKNavigationDelegate {
    let webView: WKWebView
    var onClose: (() -> Void)?
    private let instance: Instance
    private let openInBrowser: (URL) -> Void
    private var waitsForPage: Bool
    private var children: [PopupWindowController] = []
    private var titleObservation: NSKeyValueObservation?

    // With `waitsForPage`, the window stays out of sight until it has a page to show, and never comes up for one that opens in the browser.
    init(
        configuration: WKWebViewConfiguration,
        features: WKWindowFeatures,
        parent: NSWindow?,
        instance: Instance,
        waitsForPage: Bool = false,
        openInBrowser: @escaping (URL) -> Void = { NSWorkspace.shared.open($0) }
    ) {
        self.instance = instance
        self.waitsForPage = waitsForPage
        self.openInBrowser = openInBrowser
        webView = WKWebView(frame: .zero, configuration: configuration)
        let size = NSSize(width: features.width.map { CGFloat($0.doubleValue) } ?? 960, height: features.height.map { CGFloat($0.doubleValue) } ?? 720)
        let window = NSWindow(contentRect: NSRect(origin: .zero, size: size), styleMask: [.titled, .closable, .miniaturizable, .resizable], backing: .buffered, defer: false)
        window.isReleasedWhenClosed = false
        window.tabbingMode = .disallowed
        window.contentMinSize = NSSize(width: 420, height: 360)
        super.init(window: window)
        window.delegate = self
        window.contentView = webView
        webView.uiDelegate = self
        webView.navigationDelegate = self
        webView.isInspectable = true
        if let parent {
            let frame = parent.frame
            window.setFrameOrigin(NSPoint(x: frame.midX - size.width / 2, y: frame.midY - size.height / 2))
        } else {
            window.center()
        }
        window.title = instance.name
        titleObservation = webView.observe(\.title) { [weak self] view, _ in
            MainActor.assumeIsolated {
                guard let self else { return }
                let title = view.title ?? ""
                self.window?.title = title.isEmpty ? self.instance.name : title
            }
        }
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { fatalError("init(coder:) is not used") }

    func windowWillClose(_ notification: Notification) {
        children.forEach { $0.close() }
        onClose?()
    }

    func webViewDidClose(_ webView: WKWebView) {
        close()
    }

    // Not told by window.opener: a sign-in page of another site cuts that tie, and the instance's page comes back without it.
    func webView(_ webView: WKWebView, didCommit navigation: WKNavigation!) {
        webView.evaluateJavaScript(ShellScript.popupEvent)
    }

    // The page's script starts with what the main window last told it, which lies behind this one, and no one tells it more.
    func webView(_ webView: WKWebView, didFinish navigation: WKNavigation!) {
        webView.evaluateJavaScript(ShellScript.activeEvent(true))
    }

    func webView(_ webView: WKWebView, decidePolicyFor action: WKNavigationAction, preferences: WKWebpagePreferences) async -> (WKNavigationActionPolicy, WKWebpagePreferences) {
        let url = action.request.url
        if waitsForPage, action.targetFrame?.isMainFrame ?? true {
            switch NavigationPolicy.firstPage(url, instance: instance.url) {
            case .notYet:
                return (.allow, preferences)
            case .openInApp:
                waitsForPage = false
                showWindow(nil)
            case .openInBrowser(let url):
                openInBrowser(url)
                close()
                return (.cancel, preferences)
            }
        }
        switch NavigationPolicy.popupNavigation(to: url) {
        case .allow, .signInInBrowser:
            return (.allow, preferences)
        case .openExternally:
            if let url { NSWorkspace.shared.open(url) }
        case .askBeforeOpening:
            if let url {
                let window = window
                Task { @MainActor in
                    if await Dialogs.confirmOpening(url, in: window) { NSWorkspace.shared.open(url) }
                }
            }
        }
        return (.cancel, preferences)
    }

    func webView(_ webView: WKWebView, createWebViewWith configuration: WKWebViewConfiguration, for action: WKNavigationAction, windowFeatures: WKWindowFeatures) -> WKWebView? {
        let child = PopupWindowController(configuration: configuration, features: windowFeatures, parent: window, instance: instance)
        child.onClose = { [weak self, weak child] in self?.children.removeAll { $0 === child } }
        children.append(child)
        child.showWindow(nil)
        return child.webView
    }

    func webView(_ webView: WKWebView, runJavaScriptAlertPanelWithMessage message: String, initiatedByFrame frame: WKFrameInfo) async {
        await Dialogs.alert(message, in: window)
    }

    func webView(_ webView: WKWebView, runJavaScriptConfirmPanelWithMessage message: String, initiatedByFrame frame: WKFrameInfo) async -> Bool {
        await Dialogs.confirm(message, in: window)
    }

    func webView(_ webView: WKWebView, runJavaScriptTextInputPanelWithPrompt prompt: String, defaultText: String?, initiatedByFrame frame: WKFrameInfo) async -> String? {
        await Dialogs.prompt(prompt, defaultText: defaultText, in: window)
    }

    func webView(_ webView: WKWebView, runOpenPanelWith parameters: WKOpenPanelParameters, initiatedByFrame frame: WKFrameInfo) async -> [URL]? {
        await Dialogs.open(parameters, in: window)
    }
}

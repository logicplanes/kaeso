import AppKit
import Combine
import OSLog
import SwiftUI
import WebKit

@MainActor
protocol InstancePageDelegate: AnyObject {
    func pageDidChange(_ page: InstancePage)
    func pageRequestsSwitch(_ page: InstancePage)
    func page(_ page: InstancePage, choosesSidebar style: String?, transparency: Double?)
}

@MainActor
final class PageStatus: ObservableObject {
    enum Phase: Equatable {
        case loading
        case ready
        case failed(String)
    }

    @Published var phase: Phase = .loading
}

@MainActor
final class InstancePage: NSView {
    let instance: Instance
    let webView: ShellWebView
    let status = PageStatus()
    weak var delegate: InstancePageDelegate?

    enum Mode: Equatable {
        case loading
        case console
        case publicPage
        case foreign
    }

    private(set) var shellFrame = ShellFrame()
    var hasFrame: Bool { shellFrame.present }
    var sidebarCollapsed: Bool { shellFrame.collapsed }
    // CSS pixels scale with the page zoom; the window lays out in points.
    var sidebarWidth: CGFloat { hasFrame && !shellFrame.collapsed ? CGFloat(shellFrame.sidebarWidth) * webView.pageZoom : 0 }
    var panelColor: NSColor? { CSSColor.parse(shellFrame.panel) }
    private(set) var theme: String?
    private var revealed = false
    private var webTop: NSLayoutConstraint!
    private var observations: [NSKeyValueObservation] = []
    private var popups: [PopupWindowController] = []
    private let downloads = DownloadCoordinator()
    private let bridge = ScriptBridge()
    private var overlay: NSHostingView<PageOverlay>!

    init(instance: Instance, geometry: ShellGeometry, appearance: ShellAppearance) {
        self.instance = instance
        let configuration = WKWebViewConfiguration()
        configuration.websiteDataStore = WKWebsiteDataStore(forIdentifier: instance.id)
        configuration.applicationNameForUserAgent = UserAgent.applicationName
        configuration.preferences.isElementFullscreenEnabled = true
        configuration.preferences.isTextInteractionEnabled = true
        configuration.userContentController.addUserScript(
            WKUserScript(source: ShellScript.source(geometry: geometry, appearance: appearance), injectionTime: .atDocumentStart, forMainFrameOnly: true)
        )
        configuration.userContentController.add(bridge, name: ShellScript.handlerName)
        webView = ShellWebView(frame: .zero, configuration: configuration)
        super.init(frame: .zero)

        webView.setValue(false, forKey: "drawsBackground")
        webView.underPageBackgroundColor = .clear
        webView.allowsBackForwardNavigationGestures = true
        webView.allowsMagnification = false
        webView.isInspectable = true
        webView.pageZoom = Zoom.level(for: instance.id)
        webView.navigationDelegate = self
        webView.uiDelegate = self
        webView.alphaValue = 0
        webView.translatesAutoresizingMaskIntoConstraints = false
        addSubview(webView)

        overlay = NSHostingView(rootView: PageOverlay(status: status, host: instance.host, retry: { [weak self] in self?.retry() }, switchInstance: { [weak self] in
            guard let self else { return }
            self.delegate?.pageRequestsSwitch(self)
        }))
        overlay.translatesAutoresizingMaskIntoConstraints = false
        addSubview(overlay)
        webTop = webView.topAnchor.constraint(equalTo: topAnchor)
        NSLayoutConstraint.activate([
            webView.leadingAnchor.constraint(equalTo: leadingAnchor),
            webView.trailingAnchor.constraint(equalTo: trailingAnchor),
            webTop,
            webView.bottomAnchor.constraint(equalTo: bottomAnchor),
            overlay.leadingAnchor.constraint(equalTo: leadingAnchor),
            overlay.trailingAnchor.constraint(equalTo: trailingAnchor),
            overlay.topAnchor.constraint(equalTo: topAnchor),
            overlay.bottomAnchor.constraint(equalTo: bottomAnchor),
        ])

        bridge.receive = { [weak self] message in self?.handle(message) }
        observations = [
            webView.observe(\.canGoBack) { [weak self] _, _ in MainActor.assumeIsolated { self?.changed() } },
            webView.observe(\.canGoForward) { [weak self] _, _ in MainActor.assumeIsolated { self?.changed() } },
            webView.observe(\.title) { [weak self] _, _ in MainActor.assumeIsolated { self?.changed() } },
            webView.observe(\.url) { [weak self] _, _ in MainActor.assumeIsolated { self?.urlChanged() } },
        ]
        webView.load(URLRequest(url: instance.url))
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { fatalError("init(coder:) is not used") }

    var mode: Mode {
        if !revealed { return .loading }
        if isForeign { return .foreign }
        return hasFrame ? .console : .publicPage
    }

    private var isForeign: Bool {
        guard let url = webView.url, url.scheme == "https" || url.scheme == "http" else { return false }
        return !instance.owns(url)
    }

    var foreignHost: String? {
        guard isForeign, let url = webView.url else { return nil }
        return InstanceAddress.label(for: url)
    }

    // A sign-in at another site gets the window's own bar above it, so its page never sits under the window buttons.
    private func urlChanged() {
        let inset: CGFloat = isForeign ? Titlebar.height : 0
        if webTop.constant != inset { webTop.constant = inset }
        if isForeign { shellFrame = ShellFrame() }
        changed()
    }

    static func forgetData(of id: UUID) {
        Task { @MainActor in
            do {
                try await WKWebsiteDataStore.remove(forIdentifier: id)
            } catch {
                Log.web.error("could not remove the data of a removed instance: \(error.localizedDescription, privacy: .public)")
            }
        }
    }

    var title: String {
        let page = webView.title?.trimmingCharacters(in: .whitespacesAndNewlines) ?? ""
        return page.isEmpty ? instance.name : page
    }

    func place(_ geometry: ShellGeometry) {
        webView.evaluateJavaScript(ShellScript.geometryEvent(geometry))
    }

    func apply(_ appearance: ShellAppearance) {
        webView.evaluateJavaScript(ShellScript.appearanceEvent(appearance))
    }

    func toggleSidebar() {
        webView.evaluateJavaScript(ShellScript.toggleSidebarEvent)
    }

    func reload(fromOrigin: Bool = false) {
        if webView.url == nil { return retry() }
        if fromOrigin { webView.reloadFromOrigin() } else { webView.reload() }
    }

    func retry() {
        status.phase = .loading
        webView.load(URLRequest(url: webView.url.flatMap { instance.owns($0) ? $0 : nil } ?? instance.url))
    }

    func zoom(by step: Int?) {
        let level = step.map { Zoom.step(webView.pageZoom, by: $0) } ?? 1
        webView.pageZoom = level
        Zoom.save(level, for: instance.id)
        changed()
    }

    func closePopups() {
        popups.forEach { $0.close() }
        popups.removeAll()
    }

    private func changed() { delegate?.pageDidChange(self) }

    private func reveal() {
        guard !revealed else { return }
        revealed = true
        status.phase = .ready
        NSAnimationContext.runAnimationGroup { context in
            context.duration = NSWorkspace.shared.accessibilityDisplayShouldReduceMotion ? 0 : 0.22
            context.timingFunction = CAMediaTimingFunction(name: .easeOut)
            webView.animator().alphaValue = 1
        }
    }

    private func handle(_ received: ScriptBridge.Received) {
        guard let message = ShellMessage(received.body) else { return }
        if message.needsInstanceOrigin && !(received.isMainFrame && received.fromInstance(instance)) { return }
        switch message {
        case .drag:
            webView.dragWindow()
        case .theme(let value):
            theme = value
            changed()
        case .frame(let next):
            shellFrame = next
            if next.present { reveal() }
            changed()
        case .appearance(let sidebar, let transparency):
            delegate?.page(self, choosesSidebar: sidebar, transparency: transparency)
        case .switchInstance:
            delegate?.pageRequestsSwitch(self)
        }
    }
}

extension InstancePage: WKNavigationDelegate {
    func webView(_ webView: WKWebView, decidePolicyFor action: WKNavigationAction, preferences: WKWebpagePreferences) async -> (WKNavigationActionPolicy, WKWebpagePreferences) {
        Log.web.debug("navigation \(action.navigationType.rawValue) to \(action.request.url?.absoluteString ?? "", privacy: .private)")
        if action.shouldPerformDownload { return (.download, preferences) }
        let decision = NavigationPolicy.navigation(
            to: action.request.url,
            instance: instance.url,
            isMainFrame: action.targetFrame?.isMainFrame ?? true,
            clickedLink: action.navigationType == .linkActivated
        )
        switch decision {
        case .allow:
            return (.allow, preferences)
        case .openExternally:
            if let url = action.request.url { NSWorkspace.shared.open(url) }
            return (.cancel, preferences)
        }
    }

    func webView(_ webView: WKWebView, decidePolicyFor response: WKNavigationResponse) async -> WKNavigationResponsePolicy {
        if !response.canShowMIMEType { return .download }
        if let http = response.response as? HTTPURLResponse,
           http.value(forHTTPHeaderField: "Content-Disposition")?.lowercased().hasPrefix("attachment") == true {
            return .download
        }
        return .allow
    }

    func webView(_ webView: WKWebView, navigationAction: WKNavigationAction, didBecome download: WKDownload) {
        download.delegate = downloads
    }

    func webView(_ webView: WKWebView, navigationResponse: WKNavigationResponse, didBecome download: WKDownload) {
        download.delegate = downloads
    }

    func webView(_ webView: WKWebView, didFinish navigation: WKNavigation!) {
        if !revealed { status.phase = .ready }
        // The console reports its frame as it mounts; a sign-in page or an older install has none, so it shows on load.
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.35) { [weak self] in self?.reveal() }
        changed()
    }

    func webView(_ webView: WKWebView, didFailProvisionalNavigation navigation: WKNavigation!, withError error: Error) {
        fail(error)
    }

    func webView(_ webView: WKWebView, didFail navigation: WKNavigation!, withError error: Error) {
        fail(error)
    }

    func webViewWebContentProcessDidTerminate(_ webView: WKWebView) {
        webView.reload()
    }

    private func fail(_ error: Error) {
        let nsError = error as NSError
        if nsError.domain == NSURLErrorDomain && nsError.code == NSURLErrorCancelled { return }
        if nsError.domain == "WebKitErrorDomain" && (nsError.code == 102 || nsError.code == 204) { return }
        guard !revealed || webView.url == nil else { return }
        status.phase = .failed(nsError.localizedDescription)
    }
}

extension InstancePage: WKUIDelegate {
    func webView(_ webView: WKWebView, createWebViewWith configuration: WKWebViewConfiguration, for action: WKNavigationAction, windowFeatures: WKWindowFeatures) -> WKWebView? {
        let decision = NavigationPolicy.newWindow(for: action.request.url, instance: instance.url, clickedLink: action.navigationType == .linkActivated)
        if decision == .openExternally {
            if let url = action.request.url { NSWorkspace.shared.open(url) }
            return nil
        }
        let popup = PopupWindowController(configuration: configuration, features: windowFeatures, parent: window, instance: instance)
        popup.onClose = { [weak self, weak popup] in self?.popups.removeAll { $0 === popup } }
        popups.append(popup)
        popup.showWindow(nil)
        return popup.webView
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

    func webView(_ webView: WKWebView, decideMediaCapturePermissionsFor origin: WKSecurityOrigin, initiatedBy frame: WKFrameInfo, type: WKMediaCaptureType) async -> WKPermissionDecision {
        guard frame.isMainFrame, origin.matches(instance.url), type == .microphone else { return .deny }
        return .grant
    }
}

extension WKSecurityOrigin {
    func matches(_ url: URL) -> Bool {
        var parts = URLComponents()
        parts.scheme = self.protocol
        parts.host = host
        if port != 0 { parts.port = port }
        guard let origin = parts.url else { return false }
        return InstanceAddress.sameOrigin(origin, url)
    }
}

// WKUserContentController keeps its handlers alive, so the page talks to this small object instead of to itself.
@MainActor
final class ScriptBridge: NSObject, WKScriptMessageHandler {
    @MainActor
    struct Received {
        let body: Any
        let isMainFrame: Bool
        let origin: WKSecurityOrigin

        func fromInstance(_ instance: Instance) -> Bool { origin.matches(instance.url) }
    }

    var receive: ((Received) -> Void)?

    func userContentController(_ controller: WKUserContentController, didReceive message: WKScriptMessage) {
        receive?(Received(body: message.body, isMainFrame: message.frameInfo.isMainFrame, origin: message.frameInfo.securityOrigin))
    }
}

enum Log {
    static let web = Logger(subsystem: "app.kaeso.desktop", category: "web")
}

enum UserAgent {
    // Some identity providers refuse an embedded browser that doesn't name Safari; the app names the Safari on this Mac.
    static let applicationName: String = {
        let safari = Bundle(url: URL(fileURLWithPath: "/Applications/Safari.app"))?.infoDictionary?["CFBundleShortVersionString"] as? String
        let app = Bundle.main.infoDictionary?["CFBundleShortVersionString"] as? String ?? "0"
        return "Version/\(safari ?? "26.0") Safari/605.1.15 Kaeso/\(app)"
    }()
}

enum Zoom {
    static let levels: [CGFloat] = [0.75, 0.85, 0.9, 1, 1.1, 1.25, 1.5, 1.75, 2]

    static func step(_ current: CGFloat, by delta: Int) -> CGFloat {
        let index = levels.enumerated().min { abs($0.element - current) < abs($1.element - current) }?.offset ?? 3
        return levels[max(0, min(levels.count - 1, index + delta))]
    }

    static func level(for id: UUID) -> CGFloat {
        let saved = UserDefaults.standard.double(forKey: "zoom.\(id.uuidString)")
        return saved > 0 ? saved : 1
    }

    static func save(_ level: CGFloat, for id: UUID) {
        UserDefaults.standard.set(level, forKey: "zoom.\(id.uuidString)")
    }
}

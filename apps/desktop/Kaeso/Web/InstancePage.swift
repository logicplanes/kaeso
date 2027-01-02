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
    func page(_ page: InstancePage, choosesAutomaticUpdates automatic: Bool)
    func pageChecksForUpdates(_ page: InstancePage)
    func page(_ page: InstancePage, updatesItsInstallAutomatically automatic: Bool)
    func pageUpdatesItsInstall(_ page: InstancePage)
    func pageRequestsBrowserSignIn(_ page: InstancePage, recent: Bool)
}

@MainActor
final class PageStatus: ObservableObject {
    enum Phase: Equatable {
        case loading
        case ready
        case failed(PageProblem)
        case retrying(PageProblem)

        var problem: PageProblem? {
            switch self {
            case .failed(let problem), .retrying(let problem): problem
            case .loading, .ready: nil
            }
        }
    }

    @Published var phase: Phase = .loading
}

@MainActor
final class InstancePage: NSView {
    let instance: Instance
    let webView: ShellWebView
    let status = PageStatus()
    let recovery = PageRecovery()
    weak var delegate: InstancePageDelegate?

    enum Mode: Equatable {
        case loading
        case console
        case publicPage
        case foreign
    }

    private(set) var shellFrame = ShellFrame()
    var hasFrame: Bool { shellFrame.present }
    var sidebarShown: Bool { sidebarWidth > 0 && (!shellFrame.collapsed || shellFrame.over) }
    // CSS pixels scale with the page zoom; the window lays out in points.
    var sidebarWidth: CGFloat { hasFrame ? CGFloat(shellFrame.sidebarWidth) * webView.pageZoom : 0 }
    var panelColor: NSColor? { CSSColor.parse(shellFrame.panel) }
    private(set) var theme: String?
    var revealed = false
    var titlebarHeight: CGFloat = 0 { didSet { placeWebView() } }
    // Its card went with another page's and may still be where that one's is.
    var isAway = false
    var problemLayer: CALayer? { overlay.isHidden ? nil : overlay.layer }
    var problemMargins = NSEdgeInsetsZero { didSet { placeOverlay() } }
    private var webTop: NSLayoutConstraint!
    private var overlayEdges: (leading: NSLayoutConstraint, trailing: NSLayoutConstraint, top: NSLayoutConstraint, bottom: NSLayoutConstraint)!
    private var observations: [NSKeyValueObservation] = []
    private var popups: [PopupWindowController] = []
    private let downloads = DownloadCoordinator()
    private let bridge = ScriptBridge()
    private var overlay: NSHostingView<PageOverlay>!
    private var overlayShown: AnyCancellable?
    private var overlayFade: Task<Void, Never>?
    private let methodsReader: AuthMethodsReader
    private var methods: Task<AuthMethods?, Never>?
    private let defaults: UserDefaults
    private let hasSetupLink: Bool
    private var isNew = false
    var openInBrowser: (URL) -> Void = { NSWorkspace.shared.open($0) }
    var announce: (String) -> Void = { text in
        NSAccessibility.post(element: NSApp as Any, notification: .announcementRequested, userInfo: [
            .announcement: text,
            .priority: NSAccessibilityPriorityLevel.high.rawValue,
        ])
    }

    init(
        instance: Instance,
        geometry: ShellGeometry,
        appearance: ShellAppearance,
        updates: ShellUpdates? = nil,
        methods: AuthMethodsReader = AuthMethodsReader(),
        defaults: UserDefaults = .standard,
        start: URL? = nil
    ) {
        self.instance = instance
        methodsReader = methods
        self.defaults = defaults
        hasSetupLink = start.flatMap { SetupLink($0.absoluteString, of: instance.url) } != nil
        let configuration = WKWebViewConfiguration()
        configuration.websiteDataStore = WKWebsiteDataStore(forIdentifier: instance.id)
        configuration.applicationNameForUserAgent = UserAgent.applicationName
        configuration.preferences.isElementFullscreenEnabled = true
        configuration.preferences.isTextInteractionEnabled = true
        configuration.userContentController.addUserScript(
            WKUserScript(source: ShellScript.source(geometry: geometry, appearance: appearance, updates: updates, instance: instance.url), injectionTime: .atDocumentStart, forMainFrameOnly: true)
        )
        configuration.userContentController.add(bridge, name: ShellScript.handlerName)
        webView = ShellWebView(frame: .zero, configuration: configuration)
        super.init(frame: .zero)

        webView.setValue(false, forKey: "drawsBackground")
        webView.underPageBackgroundColor = .clear
        webView.allowsBackForwardNavigationGestures = true
        webView.allowsMagnification = false
        webView.isInspectable = true
        webView.pageZoom = Zoom.level(for: instance.id, in: defaults)
        webView.navigationDelegate = self
        webView.uiDelegate = self
        webView.alphaValue = 0
        webView.translatesAutoresizingMaskIntoConstraints = false
        addSubview(webView)

        overlay = NSHostingView(rootView: PageOverlay(status: status, host: instance.host, retry: { [weak self] in self?.retryAfterProblem() }, switchInstance: { [weak self] in
            guard let self else { return }
            self.delegate?.pageRequestsSwitch(self)
        }))
        overlay.translatesAutoresizingMaskIntoConstraints = false
        overlay.isHidden = true
        addSubview(overlay)
        webTop = webView.topAnchor.constraint(equalTo: topAnchor)
        overlayEdges = (
            overlay.leadingAnchor.constraint(equalTo: leadingAnchor),
            trailingAnchor.constraint(equalTo: overlay.trailingAnchor),
            overlay.topAnchor.constraint(equalTo: topAnchor),
            bottomAnchor.constraint(equalTo: overlay.bottomAnchor)
        )
        NSLayoutConstraint.activate([
            webView.leadingAnchor.constraint(equalTo: leadingAnchor),
            webView.trailingAnchor.constraint(equalTo: trailingAnchor),
            webTop,
            webView.bottomAnchor.constraint(equalTo: bottomAnchor),
            overlayEdges.leading, overlayEdges.trailing, overlayEdges.top, overlayEdges.bottom,
        ])

        bridge.receive = { [weak self] message in self?.handle(message) }
        overlayShown = status.$phase.map(\.problem).removeDuplicates().sink { [weak self] problem in self?.showOverlay(problem != nil) }
        observations = [
            webView.observe(\.canGoBack) { [weak self] _, _ in MainActor.assumeIsolated { self?.changed() } },
            webView.observe(\.canGoForward) { [weak self] _, _ in MainActor.assumeIsolated { self?.changed() } },
            webView.observe(\.title) { [weak self] _, _ in MainActor.assumeIsolated { self?.changed() } },
            webView.observe(\.url) { [weak self] _, _ in MainActor.assumeIsolated { self?.urlChanged() } },
        ]
        webView.load(URLRequest(url: start.flatMap { instance.owns($0) ? $0 : nil } ?? instance.url))
        readMethods()
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { fatalError("init(coder:) is not used") }

    // Behind a problem the page is blank; VoiceOver reads the explanation instead of an empty web area.
    override func accessibilityChildren() -> [Any]? {
        let children = super.accessibilityChildren()
        guard problem != nil else { return children }
        return children?.filter { ($0 as AnyObject) !== webView }
    }

    var mode: Mode {
        if !revealed { return .loading }
        if isForeign { return .foreign }
        return hasFrame ? .console : .publicPage
    }

    // Only the link makes the first account. The console sends everyone to its setup page until then; before 0.11.8 it showed
    // its sign-in page, where nobody could sign in yet.
    var needsSetupLink: Bool {
        guard !hasSetupLink, let url = webView.url, instance.owns(url) else { return false }
        return url.path() == "/setup" || isNew && url.path() == "/sign-in"
    }

    private var isForeign: Bool {
        guard let url = webView.url, url.scheme == "https" || url.scheme == "http" else { return false }
        return !instance.owns(url)
    }

    var foreignHost: String? {
        guard isForeign, let url = webView.url else { return nil }
        return InstanceAddress.label(for: url)
    }

    private func urlChanged() {
        placeWebView()
        if isForeign { shellFrame = ShellFrame() }
        changed()
    }

    // A sign-in at another site gets the window's own bar above it, so its page never sits under the window buttons.
    private func placeWebView() {
        let inset = isForeign ? titlebarHeight : 0
        if webTop.constant != inset { webTop.constant = inset }
    }

    private func placeOverlay() {
        let edges = [(overlayEdges.leading, problemMargins.left), (overlayEdges.trailing, problemMargins.right), (overlayEdges.top, problemMargins.top), (overlayEdges.bottom, problemMargins.bottom)]
        for (edge, margin) in edges where edge.constant != margin { edge.constant = margin }
    }

    @discardableResult
    static func forgetData(of id: UUID) -> Task<Void, Never> {
        // WebKit removes a store on its own main run loop, which exists only once WebKit has started. Removing an instance
        // in the list before any page had opened crashed the app; creating a store that never touches the disk starts it.
        _ = WKWebsiteDataStore.nonPersistent()
        return Task { @MainActor in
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

    func apply(_ updates: ShellUpdates) {
        webView.evaluateJavaScript(ShellScript.updatesEvent(updates, at: instance.url))
    }

    func apply(_ install: ShellInstall?) {
        webView.evaluateJavaScript(ShellScript.installEvent(install, at: instance.url))
    }

    // The page went on behind the closed window, so only the app knows that somebody opens Kaeso again.
    func opened() {
        webView.evaluateJavaScript(ShellScript.openedEvent(at: instance.url))
    }

    func dim(_ dimmed: Bool) {
        webView.evaluateJavaScript(ShellScript.activeEvent(!dimmed))
    }

    func toggleSidebar(byPointer pointer: Bool) {
        webView.evaluateJavaScript(ShellScript.toggleSidebarEvent(byPointer: pointer))
    }

    func measure() {
        webView.evaluateJavaScript(ShellScript.measureEvent)
    }

    func isBusy() async -> Bool {
        await withCheckedContinuation { continuation in
            webView.evaluateJavaScript(ShellScript.busyCheck) { value, _ in
                continuation.resume(returning: value as? Bool ?? false)
            }
        }
    }

    func reload(fromOrigin: Bool = false) {
        if webView.url == nil { return retry() }
        if fromOrigin { webView.reloadFromOrigin() } else { webView.reload() }
        readMethods()
    }

    func retry() {
        status.phase = .loading
        webView.load(URLRequest(url: webView.url.flatMap { instance.owns($0) ? $0 : nil } ?? instance.url))
        readMethods()
    }

    func finishBrowserSignIn(_ result: BrowserSignInResult) {
        switch result {
        case .page(let page):
            guard instance.owns(page) else { return }
            webView.load(URLRequest(url: page))
        case .handoff(let handoff):
            // The code signs in whoever holds it; it goes only to the instance's own page, never to a site the page moved on to.
            guard let shown = webView.url, instance.owns(shown) else { return }
            webView.evaluateJavaScript(ShellScript.signInCodeEvent(handoff, at: instance.url))
        }
    }

    private func readMethods() {
        methods?.cancel()
        let reader = methodsReader
        let origin = instance.url
        methods = Task { [weak self] in
            let read = await reader.read(origin)
            guard !Task.isCancelled, let self else { return read }
            let isNew = read?.isNew ?? false
            if isNew != self.isNew {
                self.isNew = isNew
                changed()
            }
            return read
        }
    }

    private func appHandoff() async -> Bool {
        guard let methods else { return false }
        return await methods.value?.appHandoff ?? false
    }

    func zoom(by step: Int?) {
        let level = step.map { Zoom.step(webView.pageZoom, by: $0) } ?? 1
        webView.pageZoom = level
        Zoom.save(level, for: instance.id, in: defaults)
        changed()
    }

    func closePopups() {
        popups.forEach { $0.close() }
        popups.removeAll()
    }

    private func changed() { delegate?.pageDidChange(self) }

    // A view above the web view, even one that lets clicks through, takes the pointer's hover, exits and cursor from WebKit, so the overlay is hidden whenever no problem shows, once the problem screen has faded out.
    private func showOverlay(_ shown: Bool) {
        overlayFade?.cancel()
        if shown {
            overlay.isHidden = false
            return
        }
        guard !overlay.isHidden else { return }
        overlayFade = Task { [weak self] in
            try? await Task.sleep(for: PageOverlay.fade)
            guard !Task.isCancelled else { return }
            self?.overlay.isHidden = true
        }
    }

    func reveal() {
        guard !revealed else { return }
        revealed = true
        recovered()
        status.phase = .ready
        NSAnimationContext.runAnimationGroup { context in
            context.duration = NSWorkspace.shared.accessibilityDisplayShouldReduceMotion ? 0 : 0.22
            context.timingFunction = CAMediaTimingFunction(name: .easeOut)
            webView.animator().alphaValue = 1
        }
        // A page that never says what it is, such as another site's, shows only here; the window's chrome follows it.
        changed()
    }

    private func handle(_ received: ScriptBridge.Received) {
        guard let message = ShellMessage(received.body) else { return }
        if message.needsInstanceOrigin && !(received.isMainFrame && received.fromInstance(instance)) { return }
        // A page kept in the background is in no window and opens nothing.
        if case .openLink(let url) = message {
            if received.webView?.window != nil, NavigationPolicy.opensLink(url, instance: instance.url) { openInBrowser(url) }
            return
        }
        // A window the page opened runs the same script with the same handler; only the page itself speaks for this window.
        guard received.webView === webView else { return }
        switch message {
        case .drag:
            webView.dragWindow()
        case .theme(let value):
            theme = value
            changed()
        case .frame(let next):
            shellFrame = next
            if next.present || next.bare { reveal() }
            changed()
        case .appearance(let sidebar, let transparency):
            delegate?.page(self, choosesSidebar: sidebar, transparency: transparency)
        case .updates(let automatic):
            delegate?.page(self, choosesAutomaticUpdates: automatic)
        case .checkForUpdates:
            delegate?.pageChecksForUpdates(self)
        case .install(let automatic):
            delegate?.page(self, updatesItsInstallAutomatically: automatic)
        case .updateInstall:
            delegate?.pageUpdatesItsInstall(self)
        case .switchInstance:
            delegate?.pageRequestsSwitch(self)
        case .browserSignIn(let recent):
            delegate?.pageRequestsBrowserSignIn(self, recent: recent)
        case .openLink:
            break
        }
    }
}

extension InstancePage: WKNavigationDelegate {
    func webView(_ webView: WKWebView, decidePolicyFor action: WKNavigationAction, preferences: WKWebpagePreferences) async -> (WKNavigationActionPolicy, WKWebpagePreferences) {
        // Links that sign someone in carry their code in the fragment, which no log gets, not even as a private value.
        Log.web.debug("navigation \(action.navigationType.rawValue) to \(String((action.request.url?.absoluteString ?? "").prefix { $0 != "#" }), privacy: .private)")
        if action.shouldPerformDownload { return (.download, preferences) }
        if opensInBrowser(action, newWindow: action.targetFrame == nil) { return (.cancel, preferences) }
        let target = action.request.url
        let page = webView.url
        let isMainFrame = action.targetFrame?.isMainFrame ?? true
        let clickedLink = action.navigationType == .linkActivated
        let leaving = NavigationPolicy.leavesSignIn(to: target, from: page, instance: instance.url, isMainFrame: isMainFrame, clickedLink: clickedLink)
        let decision = NavigationPolicy.navigation(
            to: target,
            from: page,
            instance: instance.url,
            isMainFrame: isMainFrame,
            clickedLink: clickedLink,
            appHandoff: leaving ? await appHandoff() : false
        )
        switch decision {
        case .allow:
            return (.allow, preferences)
        case .openExternally:
            if let target { NSWorkspace.shared.open(target) }
            return (.cancel, preferences)
        case .askBeforeOpening:
            if let target { askBeforeOpening(target) }
            return (.cancel, preferences)
        case .signInInBrowser:
            delegate?.pageRequestsBrowserSignIn(self, recent: false)
            return (.cancel, preferences)
        }
    }

    func webView(_ webView: WKWebView, decidePolicyFor response: WKNavigationResponse) async -> WKNavigationResponsePolicy {
        if failsAtGateway(response) { return .cancel }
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
        if stoppedAtPort() { return }
        if !revealed { status.phase = .ready }
        revealAfterLoad()
        changed()
    }

    func webView(_ webView: WKWebView, didFailProvisionalNavigation navigation: WKNavigation!, withError error: Error) {
        recordFailure(error, provisional: true)
    }

    func webView(_ webView: WKWebView, didFail navigation: WKNavigation!, withError error: Error) {
        recordFailure(error, provisional: false)
    }

    func webViewWebContentProcessDidTerminate(_ webView: WKWebView) {
        contentProcessDidTerminate()
    }
}

extension InstancePage: WKUIDelegate {
    func webView(_ webView: WKWebView, createWebViewWith configuration: WKWebViewConfiguration, for action: WKNavigationAction, windowFeatures: WKWindowFeatures) -> WKWebView? {
        if opensInBrowser(action, newWindow: true) { return nil }
        let decision = NavigationPolicy.newWindow(for: action.request.url, instance: instance.url, clickedLink: action.navigationType == .linkActivated)
        switch decision {
        case .openExternally:
            if let url = action.request.url { NSWorkspace.shared.open(url) }
            return nil
        case .askBeforeOpening:
            if let url = action.request.url { askBeforeOpening(url) }
            return nil
        case .openInApp:
            break
        }
        let waits = NavigationPolicy.startsEmpty(action.request.url) && action.sourceFrame.securityOrigin.matches(instance.url)
        let popup = PopupWindowController(configuration: configuration, features: windowFeatures, parent: window, instance: instance, waitsForPage: waits, openInBrowser: openInBrowser)
        popup.onClose = { [weak self, weak popup] in self?.popups.removeAll { $0 === popup } }
        popups.append(popup)
        if !waits { popup.showWindow(nil) }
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
        InstanceAddress.sameOrigin(scheme: self.protocol, host: host, port: port, as: url)
    }
}

// WKUserContentController keeps its handlers alive, so the page talks to this small object instead of to itself.
@MainActor
final class ScriptBridge: NSObject, WKScriptMessageHandler {
    @MainActor
    struct Received {
        let body: Any
        let webView: WKWebView?
        let isMainFrame: Bool
        let origin: WKSecurityOrigin

        func fromInstance(_ instance: Instance) -> Bool { origin.matches(instance.url) }
    }

    var receive: ((Received) -> Void)?

    func userContentController(_ controller: WKUserContentController, didReceive message: WKScriptMessage) {
        receive?(Received(body: message.body, webView: message.webView, isMainFrame: message.frameInfo.isMainFrame, origin: message.frameInfo.securityOrigin))
    }
}

enum Log {
    static let web = Logger(subsystem: "app.kaeso.desktop", category: "web")
    static let auth = Logger(subsystem: "app.kaeso.desktop", category: "auth")
}

enum UserAgent {
    // Some identity providers refuse an embedded browser that doesn't name Safari; the app names the Safari on this Mac. Every
    // site the window shows reads this, so the app's own version stays out of it.
    static let applicationName: String = {
        let safari = Bundle(url: URL(fileURLWithPath: "/Applications/Safari.app"))?.infoDictionary?["CFBundleShortVersionString"] as? String
        return "Version/\(safari ?? "26.0") Safari/605.1.15 Kaeso"
    }()
}

enum Zoom {
    static let levels: [CGFloat] = [0.75, 0.85, 0.9, 1, 1.1, 1.25, 1.5, 1.75, 2]

    static func step(_ current: CGFloat, by delta: Int) -> CGFloat {
        let index = levels.enumerated().min { abs($0.element - current) < abs($1.element - current) }?.offset ?? 3
        return levels[max(0, min(levels.count - 1, index + delta))]
    }

    static func level(for id: UUID, in defaults: UserDefaults = .standard) -> CGFloat {
        let saved = defaults.double(forKey: key(id))
        return saved > 0 ? saved : 1
    }

    static func save(_ level: CGFloat, for id: UUID, in defaults: UserDefaults = .standard) {
        defaults.set(level, forKey: key(id))
    }

    static func forget(_ id: UUID, in defaults: UserDefaults = .standard) {
        defaults.removeObject(forKey: key(id))
    }

    private static func key(_ id: UUID) -> String { "zoom.\(id.uuidString)" }
}

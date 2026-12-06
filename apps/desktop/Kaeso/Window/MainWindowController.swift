import AppKit
import Combine

@MainActor
final class MainWindowController: NSWindowController, NSWindowDelegate, InstancePageDelegate {
    let store: InstanceStore
    let appearance: AppearanceSettings
    var onSwitchInstance: () -> Void = {}
    private let root = RootView()
    private let background = NSVisualEffectView()
    private let veil = VeilView()
    private lazy var glass: NSView? = Self.makeGlass()
    private let stage = NSView()
    private let dragBand = TitlebarDragView()
    private let controls = NSStackView()
    private let address = AddressLabel()
    private lazy var sidebarButton = TitlebarButton(symbol: "sidebar.left", label: String(localized: "Show or hide the sidebar"), target: self, action: #selector(toggleSidebar(_:)))
    private lazy var backButton = TitlebarButton(symbol: "chevron.left", label: String(localized: "Back"), target: self, action: #selector(goBack(_:)))
    private lazy var forwardButton = TitlebarButton(symbol: "chevron.right", label: String(localized: "Forward"), target: self, action: #selector(goForward(_:)))
    private var controlsLeading: NSLayoutConstraint!
    private var chromeConstraints: [NSLayoutConstraint] = []
    private var pages: [UUID: InstancePage] = [:]
    private var recent: [UUID] = []
    private(set) var currentPage: InstancePage?
    private var fullScreen = false
    private var subscriptions: Set<AnyCancellable> = []

    private static let keptPages = 4

    init(store: InstanceStore, appearance: AppearanceSettings) {
        self.store = store
        self.appearance = appearance
        let window = NSWindow(
            contentRect: NSRect(x: 0, y: 0, width: 1320, height: 860),
            styleMask: [.titled, .closable, .miniaturizable, .resizable, .fullSizeContentView],
            backing: .buffered,
            defer: false
        )
        super.init(window: window)
        configure(window)
        store.$instances
            .dropFirst()
            .sink { [weak self] list in
                guard let self else { return }
                for id in self.pages.keys where !list.contains(where: { $0.id == id }) { self.discard(id) }
            }
            .store(in: &subscriptions)
        appearance.$sidebar.combineLatest(appearance.$transparency)
            .dropFirst()
            .sink { [weak self] _ in
                DispatchQueue.main.async { self?.appearanceChanged() }
            }
            .store(in: &subscriptions)
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { fatalError("init(coder:) is not used") }

    private func configure(_ window: NSWindow) {
        window.title = "Kaeso"
        window.titleVisibility = .hidden
        window.titlebarAppearsTransparent = true
        window.titlebarSeparatorStyle = .none
        window.isMovableByWindowBackground = false
        window.tabbingMode = .disallowed
        window.collectionBehavior.insert(.fullScreenPrimary)
        window.contentMinSize = NSSize(width: 720, height: 520)
        window.isReleasedWhenClosed = false
        if !window.setFrameUsingName("Main") { window.center() }
        window.setFrameAutosaveName("Main")

        window.isOpaque = false
        window.backgroundColor = .clear
        window.contentView = root
        background.material = .sidebar
        background.blendingMode = .behindWindow
        background.state = .followsWindowActiveState
        for view in [background, veil] {
            view.frame = root.bounds
            view.autoresizingMask = [.width, .height]
            root.addSubview(view)
        }
        if let glass { root.addSubview(glass) }

        for view in [stage, dragBand, controls, address] as [NSView] {
            view.translatesAutoresizingMaskIntoConstraints = false
        }
        controls.orientation = .horizontal
        controls.spacing = 2
        controls.alignment = .centerY
        controls.setViews([sidebarButton, backButton, forwardButton], in: .leading)
        controls.setCustomSpacing(8, after: sidebarButton)
        controls.detachesHiddenViews = true
        root.addSubview(stage)
        root.addSubview(dragBand)
        root.addSubview(address)
        root.addSubview(controls)
        controlsLeading = controls.leadingAnchor.constraint(equalTo: root.leadingAnchor, constant: 88)
        NSLayoutConstraint.activate([
            stage.leadingAnchor.constraint(equalTo: root.leadingAnchor),
            stage.trailingAnchor.constraint(equalTo: root.trailingAnchor),
            stage.topAnchor.constraint(equalTo: root.topAnchor),
            stage.bottomAnchor.constraint(equalTo: root.bottomAnchor),
            dragBand.leadingAnchor.constraint(equalTo: root.leadingAnchor),
            dragBand.trailingAnchor.constraint(equalTo: root.trailingAnchor),
            dragBand.topAnchor.constraint(equalTo: root.topAnchor),

            controlsLeading,

            address.centerXAnchor.constraint(equalTo: root.centerXAnchor),

            address.leadingAnchor.constraint(greaterThanOrEqualTo: controls.trailingAnchor, constant: 12),
        ])
        chromeConstraints = [
            dragBand.heightAnchor.constraint(equalToConstant: Titlebar.height),
            controls.centerYAnchor.constraint(equalTo: root.topAnchor, constant: Titlebar.height / 2),
            address.centerYAnchor.constraint(equalTo: root.topAnchor, constant: Titlebar.height / 2),
        ]
        NSLayoutConstraint.activate(chromeConstraints)
        window.delegate = self
        placeTrafficLights()
        // AppKit lays the buttons out again when the window activates or changes appearance; they go back where they belong after it.
        let buttons = [NSWindow.ButtonType.closeButton, .miniaturizeButton, .zoomButton].compactMap { window.standardWindowButton($0) }
        for view in buttons + [buttons.first?.superview, buttons.first?.superview?.superview].compactMap({ $0 }) {
            view.postsFrameChangedNotifications = true
            NotificationCenter.default.publisher(for: NSView.frameDidChangeNotification, object: view)
                .sink { [weak self] _ in self?.schedulePlacement() }
                .store(in: &subscriptions)
        }
        root.onLayout = { [weak self] in self?.placeGlass() }
        refreshChrome()
        applyAppearance()
    }

    private static func makeGlass() -> NSView? {
        guard #available(macOS 26.0, *) else { return nil }
        let glass = NSGlassEffectView()
        glass.cornerRadius = Titlebar.glassRadius
        glass.isHidden = true
        return glass
    }

    private var effectiveStyle: SidebarStyle {
        appearance.sidebar == .glass && glass == nil ? .translucent : appearance.sidebar
    }

    private func appearanceChanged() {
        applyAppearance()
        let state = appearance.shellState
        pages.values.forEach { $0.apply(state) }
    }

    private func applyAppearance() {
        let style = effectiveStyle
        let amount = appearance.transparency
        let panel = currentPage?.panelColor ?? .windowBackgroundColor
        background.isHidden = style == .solid
        background.alphaValue = Translucency.materialAlpha(amount)
        veil.color = panel
        veil.amount = style == .solid ? 1 : Translucency.veil(amount)
        if #available(macOS 26.0, *), let glass = glass as? NSGlassEffectView {
            glass.style = amount > 0.65 ? .clear : .regular
            glass.tintColor = amount < 0.35 ? panel.withAlphaComponent((0.35 - amount) * 1.6) : nil
        }
        placeChrome()
        placeGlass()
    }

    // The glass floats over the window's own color, inset like the sidebars of the system's apps, and follows the console's sidebar as it resizes or collapses.
    private func placeGlass() {
        guard let glass else { return }
        let width = effectiveStyle == .glass ? (currentPage?.sidebarWidth ?? 0) : 0
        glass.isHidden = width < 40
        guard !glass.isHidden else { return }
        let inset = Titlebar.glassInset
        let frame = NSRect(x: inset, y: inset, width: (width - inset * 2).rounded(), height: root.bounds.height - inset * 2)
        if glass.frame != frame { glass.frame = frame }
    }

    // Glass sets everything 8pt into the window, so the window buttons, the toolbar and the page's header move down with it.
    private var chromeCenter: CGFloat {
        Titlebar.height / 2 + (effectiveStyle == .glass && !fullScreen ? Titlebar.glassInset : 0)
    }

    private var geometry: ShellGeometry {
        let leading = controlsLeading.constant + 3 * Titlebar.buttonSize + 2 + 8 + 12
        return ShellGeometry(titlebar: chromeCenter + Titlebar.height / 2, leading: leading)
    }

    private func placeChrome() {
        let center = chromeCenter
        guard chromeConstraints.count == 3, chromeConstraints[1].constant != center else { return }
        chromeConstraints[0].constant = center + Titlebar.height / 2
        chromeConstraints[1].constant = center
        chromeConstraints[2].constant = center
        placeTrafficLights(force: true)
        pages.values.forEach { $0.place(geometry) }
    }

    private var placementQueued = false

    private func schedulePlacement() {
        guard !placementQueued else { return }
        placementQueued = true
        DispatchQueue.main.async { [weak self] in
            self?.placementQueued = false
            self?.placeTrafficLights()
        }
    }

    private func placeTrafficLights(force: Bool = false) {
        guard let window, !fullScreen else { return }
        TrafficLights.place(in: window, leading: Titlebar.lightsLeading, center: chromeCenter)
        let start = (TrafficLights.trailingEdge(in: window) + 14).rounded()
        if controlsLeading.constant != start || force {
            controlsLeading.constant = start
            pages.values.forEach { $0.place(geometry) }
        }
    }

    func windowDidResize(_ notification: Notification) {
        placeTrafficLights()
        placeGlass()
    }
    func windowDidBecomeKey(_ notification: Notification) { placeTrafficLights() }
    func windowDidResignKey(_ notification: Notification) { placeTrafficLights() }

    func windowWillEnterFullScreen(_ notification: Notification) {
        fullScreen = true
        controlsLeading.constant = Titlebar.fullScreenLeading
        placeChrome()
        pages.values.forEach { $0.place(geometry) }
    }

    func windowDidExitFullScreen(_ notification: Notification) {
        fullScreen = false
        placeChrome()
        placeTrafficLights()
        pages.values.forEach { $0.place(geometry) }
    }

    func windowShouldClose(_ sender: NSWindow) -> Bool {
        sender.orderOut(nil)
        return false
    }

    func show(_ id: UUID) {
        guard let instance = store[id] else { return }
        store.open(id)
        let page = pages[id] ?? makePage(instance)
        recent.removeAll { $0 == id }
        recent.insert(id, at: 0)
        while recent.count > Self.keptPages, let old = recent.last { discard(old) }
        present(page)
        refreshChrome()
        applyAppearance()
    }

    private func makePage(_ instance: Instance) -> InstancePage {
        let page = InstancePage(instance: instance, geometry: geometry, appearance: appearance.shellState)
        page.delegate = self
        pages[instance.id] = page
        return page
    }

    private func discard(_ id: UUID) {
        guard let page = pages.removeValue(forKey: id) else { return }
        recent.removeAll { $0 == id }
        page.closePopups()
        if currentPage === page {
            currentPage = nil
            refreshChrome()
        }
        page.removeFromSuperview()
    }

    private func present(_ page: InstancePage) {
        guard currentPage !== page else { return }
        let previous = currentPage
        currentPage = page
        page.translatesAutoresizingMaskIntoConstraints = false
        page.alphaValue = 0
        stage.addSubview(page)
        NSLayoutConstraint.activate([
            page.leadingAnchor.constraint(equalTo: stage.leadingAnchor),
            page.trailingAnchor.constraint(equalTo: stage.trailingAnchor),
            page.topAnchor.constraint(equalTo: stage.topAnchor),
            page.bottomAnchor.constraint(equalTo: stage.bottomAnchor),
        ])
        let visible = window?.isVisible ?? false
        let quick = !visible || NSWorkspace.shared.accessibilityDisplayShouldReduceMotion
        NSAnimationContext.runAnimationGroup { context in
            context.duration = quick ? 0 : 0.18
            context.timingFunction = CAMediaTimingFunction(name: .easeOut)
            page.animator().alphaValue = 1
            previous?.animator().alphaValue = 0
        } completionHandler: { [weak previous, weak self] in
            MainActor.assumeIsolated {
                guard let previous, self?.currentPage !== previous else { return }
                previous.removeFromSuperview()
            }
        }
        window?.makeFirstResponder(page.webView)
    }

    private func refreshChrome() {
        let page = currentPage
        let mode = page?.mode ?? .loading
        sidebarButton.isHidden = mode != .console
        backButton.isHidden = mode == .loading || mode == .publicPage
        forwardButton.isHidden = backButton.isHidden
        backButton.isEnabled = page?.webView.canGoBack ?? false
        forwardButton.isEnabled = page?.webView.canGoForward ?? false
        address.isHidden = mode != .foreign && mode != .publicPage
        address.host = page?.foreignHost ?? page?.instance.host ?? ""
        address.secure = page?.webView.url?.scheme == "https"
        dragBand.isHidden = mode == .console || mode == .publicPage
        window?.title = page?.title ?? "Kaeso"
        window?.appearance = switch mode == .foreign ? nil : page?.theme {
        case "dark": NSAppearance(named: .darkAqua)
        case "light": NSAppearance(named: .aqua)
        default: nil
        }
    }

    func pageDidChange(_ page: InstancePage) {
        guard page === currentPage else { return }
        refreshChrome()
        applyAppearance()
    }

    func page(_ page: InstancePage, choosesSidebar style: String?, transparency: Double?) {
        if let style { appearance.choose(style) }
        if let transparency { appearance.transparency = transparency }
    }

    func pageRequestsSwitch(_ page: InstancePage) {
        if page === currentPage { onSwitchInstance() }
    }

    @objc func toggleSidebar(_ sender: Any?) { currentPage?.toggleSidebar() }
    @objc func goBack(_ sender: Any?) { currentPage?.webView.goBack() }
    @objc func goForward(_ sender: Any?) { currentPage?.webView.goForward() }
    @objc func reloadPage(_ sender: Any?) { currentPage?.reload() }
    @objc func reloadPageFromOrigin(_ sender: Any?) { currentPage?.reload(fromOrigin: true) }
    @objc func zoomIn(_ sender: Any?) { currentPage?.zoom(by: 1) }
    @objc func zoomOut(_ sender: Any?) { currentPage?.zoom(by: -1) }
    @objc func actualSize(_ sender: Any?) { currentPage?.zoom(by: nil) }

    @objc func openInBrowser(_ sender: Any?) {
        guard let page = currentPage else { return }
        NSWorkspace.shared.open(page.webView.url ?? page.instance.url)
    }

    @objc func copyAddress(_ sender: Any?) {
        guard let page = currentPage else { return }
        NSPasteboard.general.clearContents()
        NSPasteboard.general.setString((page.webView.url ?? page.instance.url).absoluteString, forType: .string)
    }

    var isShowingInstance: Bool { (window?.isVisible ?? false) && currentPage != nil }

    func validate(_ item: NSMenuItem) -> Bool {
        let page = isShowingInstance ? currentPage : nil
        switch item.action {
        case #selector(goBack(_:)): return page?.webView.canGoBack ?? false
        case #selector(goForward(_:)): return page?.webView.canGoForward ?? false
        case #selector(toggleSidebar(_:)):
            item.title = page?.sidebarCollapsed == false ? String(localized: "Hide Sidebar") : String(localized: "Show Sidebar")
            return page?.mode == .console
        case #selector(reloadPage(_:)), #selector(reloadPageFromOrigin(_:)), #selector(zoomIn(_:)), #selector(zoomOut(_:)),
             #selector(actualSize(_:)), #selector(openInBrowser(_:)), #selector(copyAddress(_:)):
            return page != nil
        default:
            return true
        }
    }
}

@MainActor
final class RootView: NSView {
    var onLayout: () -> Void = {}

    override func layout() {
        super.layout()
        onLayout()
    }
}

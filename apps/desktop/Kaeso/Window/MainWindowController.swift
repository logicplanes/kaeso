import AppKit
import Combine
import WebKit

@MainActor
final class MainWindowController: NSWindowController, NSWindowDelegate, NSToolbarDelegate, NSMenuItemValidation, InstancePageDelegate {
    let store: InstanceStore
    let appearance: AppearanceSettings
    let updates: UpdateChoice?
    private let checkForUpdates: @MainActor () -> Void
    typealias PageMaker = @MainActor (Instance, ShellGeometry, ShellAppearance, ShellUpdates?, UserDefaults, URL?, String?) -> InstancePage

    var onSwitchInstance: () -> Void = {}
    var onOpenInstance: (UUID) -> Void = { _ in }
    var keyWindow: () -> NSWindow? = { NSApp.keyWindow }
    var openURL: (URL) -> Void = { NSWorkspace.shared.open($0) }
    var pasteboard = NSPasteboard.general
    var findPasteboard = NSPasteboard(name: .find)
    var runPrint: (NSPrintOperation, NSWindow) -> Void = { $0.runModal(for: $1, delegate: nil, didRun: nil, contextInfo: nil) }
    // Commands act on the page only while its window is in front: with the selector or a sign-in popup on top they would
    // reach a page the person isn't looking at.
    var isInFront: (NSWindow) -> Bool = { $0.isMainWindow || $0.isKeyWindow || $0.attachedSheet != nil }
    var bringForward: (NSWindow) -> Void = { $0.makeKeyAndOrderFront(nil) }
    private let memory: PageMemory
    private let tabMemory: TabMemory
    private let defaults: UserDefaults
    private let makeInstancePage: PageMaker
    private let root = RootView()
    private let background = NSVisualEffectView()
    private let veil = VeilView()
    private lazy var glass: NSView? = Self.makeGlass()
    private let placeholder = PagePlaceholder()
    private let stage = NSView()
    private let progress = LoadProgressBar()
    private let dragBand = TitlebarDragView()
    private let toolbar = NSToolbar(identifier: "app.kaeso.window")
    private let controls = NSStackView()
    private let controlsItem = NSView()
    private let address = AddressLabel()
    private let findBar = FindBar()
    private var findGeneration = 0
    private var findWatch = 0
    private weak var findWatched: InstancePage?
    private weak var findHighlighted: InstancePage?
    private lazy var sidebarButton = TitlebarButton(symbol: "sidebar.left", label: String(localized: "Show Sidebar"), shortcut: "⌃⌘S", target: self, action: #selector(toggleSidebar(_:)))
    private lazy var historyButton = TitlebarButton(symbol: "clock", label: String(localized: "Recent Pages"), shortcut: "", target: self, action: #selector(showRecentPages(_:)))
    private lazy var backButton = TitlebarButton(symbol: "chevron.left", label: String(localized: "Back"), shortcut: "⌘[", target: self, action: #selector(goBack(_:)))
    private lazy var forwardButton = TitlebarButton(symbol: "chevron.right", label: String(localized: "Forward"), shortcut: "⌘]", target: self, action: #selector(goForward(_:)))
    private var addressCenter: NSLayoutConstraint!
    private var addressLeading: NSLayoutConstraint!
    private var bandHeight: NSLayoutConstraint!
    private var pages: [UUID: InstancePage] = [:]
    private var sent: [UUID: ShellState] = [:]
    private var known: Set<UUID>
    private var recent: [UUID] = []
    private(set) var currentPage: InstancePage?
    private var currentSnapshot: PageSnapshot?
    private var loadObservations: [NSKeyValueObservation] = []
    private var titlebar = TitlebarMetrics(center: 0)
    private var layout = ChromeLayout.make(zoom: 1, width: 0, showsConsole: false, titlebar: 0)
    private var changingFullScreen = false
    private var closesAfterFullScreen = false
    private var fullScreen = false
    private var controlsStart: CGFloat = 0
    private var contentLeft: CGFloat?
    private lazy var controlsItemWidth = controlsItem.widthAnchor.constraint(equalToConstant: Titlebar.controlsWidth)
    private lazy var inItem = [
        controls.leadingAnchor.constraint(equalTo: controlsItem.leadingAnchor),
        controls.trailingAnchor.constraint(equalTo: controlsItem.trailingAnchor),
        controls.topAnchor.constraint(equalTo: controlsItem.topAnchor),
        controls.bottomAnchor.constraint(equalTo: controlsItem.bottomAnchor),
    ]
    private lazy var onBand = (x: controls.leadingAnchor.constraint(equalTo: root.leadingAnchor), y: controls.centerYAnchor.constraint(equalTo: root.topAnchor))
    private var displayModeWatch: NSKeyValueObservation?
    private(set) var placementQueued = false
    private var placeholderShown = false
    private var subscriptions: Set<AnyCancellable> = []
    private let browserSignIn = BrowserSignIn()
    let frameKeeper: WindowFrameKeeper

    private static let keptPages = 4

    private struct ShellState: Equatable {
        var geometry: ShellGeometry
        var appearance: ShellAppearance
        var updates: ShellUpdates?
    }

    init(
        store: InstanceStore,
        appearance: AppearanceSettings,
        updates: UpdateChoice? = nil,
        checkForUpdates: @escaping @MainActor () -> Void = {},
        defaults: UserDefaults = .standard,
        makePage: @escaping PageMaker = { InstancePage(instance: $0, geometry: $1, appearance: $2, updates: $3, defaults: $4, start: $5, tabs: $6) }
    ) {
        self.store = store
        self.appearance = appearance
        self.updates = updates
        self.checkForUpdates = checkForUpdates
        self.defaults = defaults
        memory = PageMemory(defaults: defaults)
        tabMemory = TabMemory(defaults: defaults)
        makeInstancePage = makePage
        frameKeeper = WindowFrameKeeper(defaults: defaults)
        known = Set(store.instances.map(\.id))
        let window = NSWindow(
            contentRect: NSRect(origin: .zero, size: WindowFrame.preferredSize),
            styleMask: [.titled, .closable, .miniaturizable, .resizable, .fullSizeContentView],
            backing: .buffered,
            defer: false
        )
        super.init(window: window)
        configure(window)
        browserSignIn.onSignedIn = { [weak self] id, result in self?.finishBrowserSignIn(for: id, with: result) }
        store.$instances
            .dropFirst()
            .sink { [weak self] list in self?.instancesChanged(list) }
            .store(in: &subscriptions)
        // @Published sends before the new value is stored, so the window reads the settings once they hold it.
        appearance.$sidebar.combineLatest(appearance.$transparency, appearance.$reducesTransparency)
            .dropFirst()
            .sink { [weak self] _ in
                DispatchQueue.main.async { self?.appearanceChanged() }
            }
            .store(in: &subscriptions)
        updates?.$automatic
            .dropFirst()
            .sink { [weak self] _ in
                DispatchQueue.main.async { self?.placePages() }
            }
            .store(in: &subscriptions)
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { fatalError("init(coder:) is not used") }

    private func configure(_ window: NSWindow) {
        window.title = "Kaeso"
        window.titleVisibility = .hidden
        // Transparent, so the page under the title bar keeps the pointer wherever no button stands on it.
        window.titlebarAppearsTransparent = true
        window.titlebarSeparatorStyle = .none
        window.isMovableByWindowBackground = false
        window.tabbingMode = .disallowed
        window.collectionBehavior.insert(.fullScreenPrimary)
        window.contentMinSize = NSSize(width: 600, height: 460)
        window.isReleasedWhenClosed = false
        window.isOpaque = false
        window.backgroundColor = .clear
        window.contentView = root
        root.wantsLayer = true
        frameKeeper.attach(to: window)

        background.material = .sidebar
        background.blendingMode = .behindWindow
        background.state = .followsWindowActiveState
        for view in [background, veil, placeholder] as [NSView] {
            view.frame = root.bounds
            view.autoresizingMask = [.width, .height]
        }
        root.addSubview(background)
        root.addSubview(veil)
        if let glass { root.addSubview(glass) }
        root.addSubview(placeholder)
        placeholder.isHidden = true

        for view in [stage, dragBand, address] as [NSView] {
            view.translatesAutoresizingMaskIntoConstraints = false
        }
        controls.orientation = .horizontal
        controls.spacing = Titlebar.buttonGap
        controls.alignment = .centerY
        controls.setViews([sidebarButton, historyButton, backButton, forwardButton], in: .leading)
        controls.setCustomSpacing(Titlebar.sidebarGap, after: sidebarButton)
        controls.translatesAutoresizingMaskIntoConstraints = false
        controlsItem.addSubview(controls)
        NSLayoutConstraint.activate(inItem + [controlsItemWidth, controlsItem.heightAnchor.constraint(equalToConstant: Titlebar.buttonSize)])
        root.addSubview(stage)
        root.addSubview(progress)
        root.addSubview(dragBand)
        root.addSubview(address)
        // The toolbar lays the window out before the first placement; the find bar's own constraints need its width by then.
        findBar.setFrameSize(FindBar.size)
        root.addSubview(findBar)
        addressCenter = address.centerYAnchor.constraint(equalTo: root.topAnchor)
        addressLeading = address.leadingAnchor.constraint(greaterThanOrEqualTo: root.leadingAnchor)
        bandHeight = dragBand.heightAnchor.constraint(equalToConstant: 0)
        NSLayoutConstraint.activate([
            stage.leadingAnchor.constraint(equalTo: root.leadingAnchor),
            stage.trailingAnchor.constraint(equalTo: root.trailingAnchor),
            stage.topAnchor.constraint(equalTo: root.topAnchor),
            stage.bottomAnchor.constraint(equalTo: root.bottomAnchor),
            dragBand.leadingAnchor.constraint(equalTo: root.leadingAnchor),
            dragBand.trailingAnchor.constraint(equalTo: root.trailingAnchor),
            dragBand.topAnchor.constraint(equalTo: root.topAnchor),
            bandHeight,
            addressCenter,
            addressLeading,
            address.centerXAnchor.constraint(equalTo: root.centerXAnchor),
            address.trailingAnchor.constraint(lessThanOrEqualTo: root.trailingAnchor, constant: -16),
        ])

        findBar.onFind = { [weak self] text, backwards in self?.find(text, backwards: backwards) }
        findBar.onRecount = { [weak self] in
            guard let self, let page = self.currentPage else { return }
            self.recountMatches()
            self.watchForFind(in: page)
        }
        findBar.onClose = { [weak self] in
            guard let self else { return }
            self.stopWatchingForFind()
            if let page = self.findHighlighted { PageFind.release(page.webView) }
            self.findHighlighted = nil
            guard let page = self.currentPage else { return }
            self.window?.makeFirstResponder(page.webView)
        }
        backButton.historyMenu = { [weak self] in self?.historyMenu(back: true) }
        forwardButton.historyMenu = { [weak self] in self?.historyMenu(back: false) }

        window.delegate = self
        addToolbar(to: window)
        // The window's title bar is read, never set: when AppKit lays it out again, such as for another toolbar display mode,
        // the page and the views beside the bar follow.
        for view in [window.standardWindowButton(.closeButton), controlsItem].compactMap({ $0 }) {
            view.postsFrameChangedNotifications = true
            NotificationCenter.default.publisher(for: NSView.frameDidChangeNotification, object: view)
                .sink { [weak self] _ in self?.schedulePlacement() }
                .store(in: &subscriptions)
        }
        root.onLayout = { [weak self] in self?.placeAll() }
        refresh()
    }

    // A unified toolbar, as Safari's and Finder's: AppKit sets the window buttons for its height on each macOS, and Kaeso's
    // buttons are its first item, on their centre line at AppKit's own distance from them.
    private func addToolbar(to window: NSWindow) {
        toolbar.delegate = self
        toolbar.displayMode = .iconOnly
        toolbar.allowsUserCustomization = false
        if #available(macOS 15.0, *) { toolbar.allowsDisplayModeCustomization = false }
        // macOS 14 still offers the display modes in the toolbar's menu; with text only, Kaeso's buttons would vanish.
        displayModeWatch = toolbar.observe(\.displayMode) { toolbar, _ in
            MainActor.assumeIsolated { if toolbar.displayMode != .iconOnly { toolbar.displayMode = .iconOnly } }
        }
        window.toolbarStyle = .unified
        window.toolbar = toolbar
        window.layoutIfNeeded()
        readTitlebar()
    }

    func toolbarDefaultItemIdentifiers(_ toolbar: NSToolbar) -> [NSToolbarItem.Identifier] { [.windowControls] }

    func toolbarAllowedItemIdentifiers(_ toolbar: NSToolbar) -> [NSToolbarItem.Identifier] { [.windowControls] }

    func toolbar(_ toolbar: NSToolbar, itemForItemIdentifier itemIdentifier: NSToolbarItem.Identifier, willBeInsertedIntoToolbar flag: Bool) -> NSToolbarItem? {
        guard itemIdentifier == .windowControls else { return nil }
        let item = NSToolbarItem(itemIdentifier: itemIdentifier)
        item.view = controlsItem
        // From macOS 26 an item without this stands on a glass capsule; the buttons show their own hover, as before.
        item.isBordered = false
        item.visibilityPriority = .user
        return item
    }

    private static func makeGlass() -> NSView? {
        guard #available(macOS 26.0, *) else { return nil }
        let glass = NSGlassEffectView()
        glass.cornerRadius = Titlebar.cardRadius
        glass.isHidden = true
        return glass
    }

    private var style: SidebarStyle {
        let style = appearance.effective
        return style == .glass && glass == nil ? .translucent : style
    }

    private func instancesChanged(_ list: [Instance]) {
        let ids = Set(list.map(\.id))
        for id in known.subtracting(ids) {
            memory.forget(id)
            tabMemory.forget(id)
            Zoom.forget(id, in: defaults)
        }
        known = ids
        for id in pages.keys where !ids.contains(id) { discard(id) }
        if currentPage != nil { refreshChrome() }
    }

    private func appearanceChanged() {
        crossfade()
        refresh()
    }

    // A new look fades in, as the system's own appearance changes do, instead of snapping from one material to the next.
    private func crossfade() {
        guard window?.isVisible == true, !NSWorkspace.shared.accessibilityDisplayShouldReduceMotion, let layer = root.layer else { return }
        let fade = CATransition()
        fade.type = .fade
        fade.duration = 0.2
        fade.timingFunction = CAMediaTimingFunction(name: .easeInEaseOut)
        layer.add(fade, forKey: "look")
    }

    private func refresh() {
        refreshChrome()
        applyLook()
        placeAll()
    }

    private var chromeInput: (zoom: CGFloat, console: Bool) {
        guard let page = currentPage else { return (1, false) }
        switch page.mode {
        case .console: return (page.webView.pageZoom, true)
        case .publicPage: return (page.webView.pageZoom, false)
        case .foreign: return (1, false)
        case .loading: return page.problem == nil ? (page.webView.pageZoom, currentSnapshot?.console ?? false) : (1, false)
        }
    }

    private var waitsForPage: Bool {
        guard let page = currentPage else { return false }
        return page.mode == .loading && page.problem == nil
    }

    private var sidebarWidth: CGFloat {
        guard let page = currentPage else { return 0 }
        if page.mode == .console { return page.sidebarWidth }
        guard waitsForPage, let snapshot = currentSnapshot, snapshot.console, !snapshot.collapsed else { return 0 }
        return CGFloat(snapshot.sidebarWidth) * page.webView.pageZoom
    }

    private var cardFrame: NSRect {
        let input = chromeInput
        guard input.console else { return root.bounds }
        let wide = ChromeLayout.isWide(width: root.bounds.width, zoom: input.zoom)
        return PageCard.frame(in: root.bounds, layout: layout, sidebar: wide ? sidebarWidth : 0, wide: wide)
    }

    private func placeAll() {
        readTitlebar()
        let input = chromeInput
        let next = ChromeLayout.make(zoom: input.zoom, width: root.bounds.width, showsConsole: input.console, titlebar: band)
        if next != layout { layout = next }
        placeControls()
        if addressCenter.constant != band / 2 { addressCenter.constant = band / 2 }
        if addressLeading.constant != leading { addressLeading.constant = leading }
        if bandHeight.constant != band { bandHeight.constant = band }
        for page in pages.values where page.titlebarHeight != band { page.titlebarHeight = band }
        placeGlass()
        placePlaceholder()
        placeOverlays()
        placePages()
    }

    private func schedulePlacement() {
        guard !placementQueued else { return }
        placementQueued = true
        DispatchQueue.main.async { [weak self] in
            self?.placementQueued = false
            self?.placeAll()
        }
    }

    // During the move into or out of full screen the window buttons are on their way between windows; the bar keeps what it was.
    private func readTitlebar() {
        guard !changingFullScreen, !fullScreen, let window else { return }
        if let metrics = TitlebarMetrics.read(from: window) { titlebar = metrics }
        if controlsItem.window === window, !controlsItem.isHiddenOrHasHiddenAncestor {
            controlsStart = controlsItem.convert(controlsItem.bounds, to: nil).minX
        }
    }

    // The band keeps its height in full screen, where AppKit shows no window buttons to read it from.
    private var band: CGFloat { titlebar.center > 0 ? titlebar.height : Titlebar.pageHeader }

    // The room the page leaves on the title bar for the window's controls, all of them, as the console shows them.
    private var leading: CGFloat { controlsStart + Titlebar.controlsWidth + Titlebar.pageGap }

    // The console's sidebar while it stands beside the page: where its first row's content starts and ends, in points.
    private var sidebarRow: (left: CGFloat, right: CGFloat)? {
        guard let page = currentPage, page.mode == .console, isWide, page.sidebarWidth > 0,
              let left = page.shellFrame.contentLeft, let right = page.shellFrame.contentRight else { return nil }
        let zoom = page.webView.pageZoom
        return (CGFloat(left) * zoom, CGFloat(right) * zoom)
    }

    // Recent pages, back and forward end where the sidebar's first row ends, the last symbol over its last one; with the sidebar
    // hidden, or a narrow window, they follow the sidebar button. Full screen shows no window buttons and hides the toolbar with the menu
    // bar, so the buttons stand on the band itself there, the sidebar button on the sidebar's content edge, where it stays
    // while the sidebar hides.
    private func placeControls() {
        let row = sidebarRow
        if let row { contentLeft = row.left }
        if fullScreen {
            controlsStart = ((contentLeft ?? Titlebar.sidebarContent * layout.zoom) - glyphInset(sidebarButton)).rounded()
            if onBand.x.constant != controlsStart { onBand.x.constant = controlsStart }
            if onBand.y.constant != band / 2 { onBand.y.constant = band / 2 }
        }
        var gap = Titlebar.sidebarGap
        if let row {
            let history = row.right + glyphInset(forwardButton) - 3 * Titlebar.buttonSize - 2 * Titlebar.buttonGap
            gap = max(gap, (history - controlsStart - Titlebar.buttonSize).rounded())
        }
        if controls.customSpacing(after: sidebarButton) != gap { controls.setCustomSpacing(gap, after: sidebarButton) }
        let width = Titlebar.controlsWidth - Titlebar.sidebarGap + gap
        if controlsItemWidth.constant != width { controlsItemWidth.constant = width }
    }

    // How far a button's symbol stands in from the button's edge.
    private func glyphInset(_ button: TitlebarButton) -> CGFloat {
        ((Titlebar.buttonSize - (button.image?.size.width ?? Titlebar.buttonSize)) / 2).rounded()
    }

    // The buttons stand in the toolbar in a window, and on the band in full screen, where the toolbar shows only with the menu bar.
    private func dock(onBand: Bool) {
        let host: NSView = onBand ? root : controlsItem
        guard controls.superview !== host else { return }
        controls.removeFromSuperview()
        host.addSubview(controls)
        NSLayoutConstraint.activate(onBand ? [self.onBand.x, self.onBand.y] : inItem)
    }

    // The glass floats over the window's own color, inset like the sidebars of the system's apps, and follows the console's sidebar as it resizes or collapses.
    private func placeGlass() {
        guard let glass else { return }
        let wide = ChromeLayout.isWide(width: root.bounds.width, zoom: layout.zoom)
        let width = style == .glass && wide && chromeInput.console ? sidebarWidth : 0
        glass.isHidden = width < 40
        guard !glass.isHidden else { return }
        let frame = NSRect(x: layout.inset, y: layout.inset, width: (width - layout.inset * 2).rounded(), height: root.bounds.height - layout.inset * 2)
        if glass.frame != frame { glass.frame = frame }
        if #available(macOS 26.0, *), let glass = glass as? NSGlassEffectView, glass.cornerRadius != layout.radius {
            glass.cornerRadius = layout.radius
        }
    }

    private func placePlaceholder() {
        guard waitsForPage, let page = currentPage else {
            hidePlaceholder()
            return
        }
        if let snapshot = currentSnapshot, snapshot.console, let color = CSSColor.parse(snapshot.panel) {
            let card = ChromeLayout.isWide(width: root.bounds.width, zoom: layout.zoom)
            placeholder.cardFrame = cardFrame
            placeholder.cardColor = color
            placeholder.cardRadius = card ? layout.radius : 0
            placeholder.cardEdge = card
        } else {
            placeholder.cardFrame = nil
            placeholder.cardColor = nil
        }
        if !placeholderShown {
            placeholderShown = true
            placeholder.alphaValue = 1
            placeholder.isHidden = false
            placeholder.startWaiting(for: page.instance.host)
        }
    }

    private func hidePlaceholder() {
        guard placeholderShown else { return }
        placeholderShown = false
        placeholder.stopWaiting()
        let quick = NSWorkspace.shared.accessibilityDisplayShouldReduceMotion || currentPage?.problem != nil
        NSAnimationContext.runAnimationGroup { context in
            context.duration = quick ? 0 : 0.22
            placeholder.animator().alphaValue = 0
        } completionHandler: { [weak self] in
            MainActor.assumeIsolated {
                guard let self, !self.placeholderShown else { return }
                self.placeholder.isHidden = true
            }
        }
    }

    // The loading bar and the find bar sit under the first row of the page: the card's header, or the title bar.
    private func placeOverlays() {
        let card = cardFrame
        let top = card == root.bounds ? root.bounds.height - layout.titlebar : card.maxY - Titlebar.pageHeader * layout.zoom
        let bar = NSRect(x: card.minX, y: top - 2, width: card.width, height: 2).integral
        if progress.frame != bar { progress.frame = bar }
        let size = FindBar.size
        let find = NSRect(x: card.maxX - size.width - 12, y: top - 10 - size.height, width: size.width, height: size.height).integral
        if findBar.frame != find { findBar.frame = find }
    }

    private func geometry(for page: InstancePage) -> ShellGeometry {
        ChromeLayout.make(zoom: page.webView.pageZoom, width: root.bounds.width, showsConsole: true, titlebar: band)
            .geometry(leading: leading)
    }

    private func placePages() {
        for page in pages.values { sync(page) }
    }

    private func sync(_ page: InstancePage) {
        let id = page.instance.id
        let next = ShellState(geometry: geometry(for: page), appearance: appearance.shellState, updates: updates?.shellState)
        let last = sent[id]
        guard last != next else { return }
        if last?.geometry != next.geometry { page.place(next.geometry) }
        if last?.appearance != next.appearance { page.apply(next.appearance) }
        if last?.updates != next.updates, let choice = next.updates { page.apply(choice) }
        page.refreshShellScript(geometry: next.geometry, appearance: next.appearance, updates: next.updates)
        sent[id] = next
    }

    private func applyLook() {
        let style = style
        let amount = appearance.transparency
        let panel = currentPage?.panelColor ?? CSSColor.parse(currentSnapshot?.panel) ?? .windowBackgroundColor
        background.isHidden = style == .solid
        background.alphaValue = Translucency.materialAlpha(amount)
        veil.color = panel
        veil.amount = style == .solid ? 1 : Translucency.veil(amount)
        if #available(macOS 26.0, *), let glass = glass as? NSGlassEffectView {
            let look: NSGlassEffectView.Style = amount > 0.65 ? .clear : .regular
            if glass.style != look { glass.style = look }
            glass.tintColor = amount < 0.35 ? panel.withAlphaComponent((0.35 - amount) * 1.6) : nil
        }
    }

    private func refreshChrome() {
        let page = currentPage
        let mode = page?.mode ?? .loading
        let failed = page?.problem != nil
        // The buttons stay on the title bar whatever the page shows, so it never stands empty; one that has nothing to do is off.
        sidebarButton.isEnabled = mode == .console && !failed
        let state = MenuState(page: page, wide: isWide, findText: false)
        sidebarButton.relabel(state.sidebarTitle)
        historyButton.isEnabled = !(page?.tabs?.visited.isEmpty ?? true)
        backButton.isEnabled = state.canGoBack
        forwardButton.isEnabled = state.canGoForward
        address.isHidden = mode != .foreign && mode != .publicPage
        address.host = page?.foreignHost ?? page?.instance.host ?? ""
        address.secure = page?.webView.url?.scheme == "https"
        dragBand.isHidden = mode == .console || mode == .publicPage
        let name = page.map { store[$0.instance.id]?.name ?? $0.instance.name }
        let title = WindowTitle.text(pageTitle: page?.webView.title, instanceName: name, mode: mode, failed: failed)
        if window?.title != title { window?.title = title }
        let theme = switch mode {
        case .foreign: nil as String?
        case .loading: page?.theme ?? currentSnapshot?.theme
        case .console, .publicPage: page?.theme
        }
        let look: NSAppearance? = switch theme {
        case "dark": NSAppearance(named: .darkAqua)
        case "light": NSAppearance(named: .aqua)
        default: nil
        }
        if window?.appearance?.name != look?.name { window?.appearance = look }
    }

    func windowDidResize(_ notification: Notification) { placeAll() }
    func windowDidChangeBackingProperties(_ notification: Notification) { placeAll() }

    // The toolbar stays shown and only hides with the menu bar: AppKit keeps a hidden toolbar hidden after full screen, and
    // the window buttons would then leave the title bar's centre line. In full screen the buttons stand on the band instead.
    func window(_ window: NSWindow, willUseFullScreenPresentationOptions proposedOptions: NSApplication.PresentationOptions = []) -> NSApplication.PresentationOptions {
        proposedOptions.union([.autoHideMenuBar, .autoHideToolbar])
    }

    // The band keeps its height and the page its shape either way, so neither animation shows the page moving; only the
    // buttons change places, before AppKit animates the window.
    func windowWillEnterFullScreen(_ notification: Notification) {
        changingFullScreen = true
        setFullScreen(true)
    }

    // A screen narrower than the window shows the console's narrow layout, so the page measures its sidebar again either way.
    func windowDidEnterFullScreen(_ notification: Notification) {
        changingFullScreen = false
        placeAll()
        measureWhileSettling()
    }

    func windowWillExitFullScreen(_ notification: Notification) {
        changingFullScreen = true
        setFullScreen(false)
    }

    func windowDidExitFullScreen(_ notification: Notification) {
        changingFullScreen = false
        placeAll()
        measureWhileSettling()
        if closesAfterFullScreen {
            closesAfterFullScreen = false
            window?.orderOut(nil)
        }
    }

    func windowDidFailToEnterFullScreen(_ window: NSWindow) {
        changingFullScreen = false
        setFullScreen(false)
    }

    func windowDidFailToExitFullScreen(_ window: NSWindow) {
        changingFullScreen = false
        closesAfterFullScreen = false
        setFullScreen(true)
    }

    // WebKit holds a page's rendering back for a while after its window changes spaces, so the page may take its new width
    // after the first measure and report nothing of its own until it draws again; the window asks it a few more times.
    private func measureWhileSettling() {
        currentPage?.measure()
        for delay in [0.25, 0.5, 1, 2] {
            DispatchQueue.main.asyncAfter(deadline: .now() + delay) { [weak self] in self?.currentPage?.measure() }
        }
    }

    private func setFullScreen(_ on: Bool) {
        fullScreen = on
        dock(onBand: on)
        placeAll()
    }

    // The window only hides, so the pages and their sessions stay; a full-screen window leaves its space first.
    func windowShouldClose(_ sender: NSWindow) -> Bool {
        if sender.styleMask.contains(.fullScreen) {
            closesAfterFullScreen = true
            sender.toggleFullScreen(nil)
        } else {
            sender.orderOut(nil)
        }
        return false
    }

    func show(_ id: UUID) {
        guard let instance = store[id] else { return }
        store.open(id)
        currentSnapshot = memory[id]
        let page = pages[id] ?? makePage(instance)
        recent.removeAll { $0 == id }
        recent.insert(id, at: 0)
        while recent.count > Self.keptPages, let old = recent.last { discard(old) }
        present(page)
        refresh()
        root.layoutSubtreeIfNeeded()
    }

    private func makePage(_ instance: Instance) -> InstancePage {
        let zoom = Zoom.level(for: instance.id, in: defaults)
        let geometry = ChromeLayout.make(zoom: zoom, width: root.bounds.width, showsConsole: true, titlebar: band)
            .geometry(leading: leading)
        let state = appearance.shellState
        let choice = updates?.shellState
        let saved = tabMemory[instance.id]
        let start = memory.takeRelaunch(for: instance.id) ?? saved?.front.flatMap { URL(string: $0.url, relativeTo: instance.url)?.absoluteURL }
        let page = makeInstancePage(instance, geometry, state, choice, defaults, start, saved?.saved ?? "null")
        page.titlebarHeight = band
        page.recovery.expectsConsole = memory[instance.id]?.console ?? false
        page.delegate = self
        pages[instance.id] = page
        sent[instance.id] = ShellState(geometry: geometry, appearance: state, updates: choice)
        return page
    }

    private func discard(_ id: UUID) {
        guard let page = pages.removeValue(forKey: id) else { return }
        recent.removeAll { $0 == id }
        sent.removeValue(forKey: id)
        page.closePopups()
        page.stopRecovering()
        if currentPage === page {
            currentPage = nil
            currentSnapshot = nil
            loadObservations = []
            refresh()
        }
        page.removeFromSuperview()
    }

    private func present(_ page: InstancePage) {
        guard currentPage !== page else { return }
        let previous = currentPage
        currentPage = page
        if findBar.isShown { findBar.close(nil) }
        observeLoading(page)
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

    private func observeLoading(_ page: InstancePage) {
        loadObservations = [
            page.webView.observe(\.estimatedProgress) { [weak self] _, _ in MainActor.assumeIsolated { self?.loadingChanged() } },
            page.webView.observe(\.isLoading) { [weak self] _, _ in MainActor.assumeIsolated { self?.loadingChanged() } },
        ]
        loadingChanged()
    }

    private func loadingChanged() {
        guard let page = currentPage else { return progress.update(loading: false, progress: 0) }
        progress.update(loading: page.webView.isLoading && page.problem == nil, progress: page.webView.estimatedProgress)
    }

    private func remember(_ page: InstancePage) {
        guard page.revealed, page.problem == nil, page.mode == .console || page.mode == .publicPage else { return }
        let frame = page.shellFrame
        let snapshot = PageSnapshot(console: page.mode == .console, sidebarWidth: frame.sidebarWidth, collapsed: frame.collapsed, panel: frame.panel, theme: page.theme)
        page.recovery.expectsConsole = snapshot.console
        if page === currentPage {
            guard currentSnapshot != snapshot else { return }
            currentSnapshot = snapshot
        }
        memory.remember(snapshot, for: page.instance.id)
    }

    func prepareForRelaunch() {
        frameKeeper.save()
        if let page = currentPage, let url = page.webView.url, page.instance.owns(url) {
            memory.rememberRelaunch(at: url, for: page.instance.id)
        }
    }

    func forgetRelaunch() {
        memory.forgetRelaunch()
    }

    func isBusy() async -> Bool {
        if window?.attachedSheet != nil || NSApp.modalWindow != nil || DownloadProgress.shared.isDownloading { return true }
        for page in pages.values where await page.isBusy() { return true }
        return false
    }

    func pageDidChange(_ page: InstancePage) {
        remember(page)
        sync(page)
        guard page === currentPage else { return }
        if page.problem != nil, findBar.isShown { findBar.close(nil) }
        if findBar.isShown, !page.webView.isLoading {
            recountMatches()
            watchForFind(in: page, again: true)
        }
        refresh()
        loadingChanged()
    }

    func page(_ page: InstancePage, choosesSidebar style: String?, transparency: Double?) {
        if let style { appearance.choose(style) }
        if let transparency { appearance.transparency = transparency }
    }

    func page(_ page: InstancePage, choosesAutomaticUpdates automatic: Bool) {
        updates?.automatic = automatic
    }

    func pageChecksForUpdates(_ page: InstancePage) {
        if updates != nil { checkForUpdates() }
    }

    func pageRequestsSwitch(_ page: InstancePage) {
        if page === currentPage { onSwitchInstance() }
    }

    func pageDidChangeTabs(_ page: InstancePage) {
        if let tabs = page.tabs { tabMemory.remember(tabs, for: page.instance.id) }
        guard page === currentPage else { return }
        refreshChrome()
    }

    func pageRequestsCloseWindow(_ page: InstancePage) {
        guard page === currentPage else { return }
        window?.performClose(nil)
    }

    func pageRequestsBrowserSignIn(_ page: InstancePage, recent: Bool) {
        browserSignIn.start(for: page.instance, anchor: page.window ?? window, recent: recent)
    }

    private func finishBrowserSignIn(for id: UUID, with result: BrowserSignInResult) {
        guard store[id] != nil else { return }
        NSApp.activate()
        onOpenInstance(id)
        pages[id]?.finishBrowserSignIn(result)
    }

    // The console keeps each tab's history; another site's page, or a console without tabs, keeps the web view's.
    private func historyMenu(back: Bool) -> NSMenu? {
        guard let page = currentPage else { return nil }
        if page.drawsTabs, let tabs = page.tabs {
            let menu = NSMenu()
            for (step, entry) in (back ? tabs.back : tabs.forward).prefix(20).enumerated() {
                let item = NSMenuItem(title: entry.title.isEmpty ? InstanceAddress.label(for: page.instance.url) : entry.title, action: #selector(goToTabHistoryItem(_:)), keyEquivalent: "")
                item.tag = back ? -(step + 1) : step + 1
                item.target = self
                menu.addItem(item)
            }
            return menu
        }
        let list = page.webView.backForwardList
        let entries = back ? Array(list.backList.reversed()) : list.forwardList
        let menu = NSMenu()
        for entry in entries.prefix(20) {
            let title = entry.title?.trimmingCharacters(in: .whitespacesAndNewlines) ?? ""
            let item = NSMenuItem(title: title.isEmpty ? InstanceAddress.label(for: entry.url) : title, action: #selector(goToHistoryItem(_:)), keyEquivalent: "")
            item.representedObject = entry
            item.target = self
            menu.addItem(item)
        }
        return menu
    }

    private var pageAddress: URL? {
        guard let page = currentPage else { return nil }
        if let url = page.webView.url, page.instance.owns(url) { return url }
        return page.instance.url
    }

    private func find(_ text: String, backwards: Bool) {
        guard let page = currentPage else { return }
        if findPasteboard.string(forType: .string) != text {
            findPasteboard.clearContents()
            findPasteboard.setString(text, forType: .string)
        }
        let configuration = WKFindConfiguration()
        configuration.backwards = backwards
        configuration.caseSensitive = false
        configuration.wraps = true
        findGeneration += 1
        let generation = findGeneration
        PageFind.highlight(page.webView)
        findHighlighted = page
        page.webView.find(text, configuration: configuration) { [weak self] result in
            guard let self, generation == self.findGeneration else { return }
            guard result.matchFound else { return self.findBar.report(FindMatches(total: 0)) }
            PageFind.count(text, in: page.webView) { [weak self] matches in
                guard let self, generation == self.findGeneration, self.currentPage === page else { return }
                // WebKit found a match, so a count of none means the page couldn't be read; no count is better than a wrong one.
                self.findBar.report(matches?.total == 0 ? nil : matches)
            }
        }
        watchForFind(in: page)
    }

    private func recountMatches() {
        guard findBar.isShown, let page = currentPage, !findBar.text.isEmpty else { return }
        let generation = findGeneration
        PageFind.count(findBar.text, in: page.webView) { [weak self] matches in
            guard let self, generation == self.findGeneration, self.currentPage === page, self.findBar.isShown else { return }
            self.findBar.report(matches)
        }
    }

    // While the bar is open the count follows the page: its text changing, or another page loading in its place.
    private func watchForFind(in page: InstancePage, again: Bool = false) {
        guard findBar.isShown, again || findWatched !== page else { return }
        findWatch += 1
        let watch = findWatch
        findWatched = page
        PageFind.watch(page.webView) { [weak self, weak page] changed in
            guard let self, watch == self.findWatch else { return }
            self.findWatched = nil
            guard changed, let page, page === self.currentPage else { return }
            self.recountMatches()
            self.watchForFind(in: page)
        }
    }

    private func stopWatchingForFind() {
        findGeneration += 1
        findWatch += 1
        if let page = findWatched { PageFind.stopWatching(page.webView) }
        findWatched = nil
    }

    @objc func toggleSidebar(_ sender: Any?) { currentPage?.toggleSidebar() }
    @objc func goBack(_ sender: Any?) {
        guard let page = currentPage, !page.historyCommand("back") else { return }
        page.webView.goBack()
    }

    @objc func goForward(_ sender: Any?) {
        guard let page = currentPage, !page.historyCommand("forward") else { return }
        page.webView.goForward()
    }
    @objc func zoomIn(_ sender: Any?) { currentPage?.zoom(by: 1) }
    @objc func zoomOut(_ sender: Any?) { currentPage?.zoom(by: -1) }
    @objc func actualSize(_ sender: Any?) { currentPage?.zoom(by: nil) }

    @objc func reloadPage(_ sender: Any?) {
        guard let page = currentPage else { return }
        if page.problem != nil { page.retryAfterProblem() } else { page.reload() }
    }

    @objc func reloadPageFromOrigin(_ sender: Any?) {
        guard let page = currentPage else { return }
        if page.problem != nil { page.retryAfterProblem() } else { page.reload(fromOrigin: true) }
    }

    @objc func goToHistoryItem(_ sender: NSMenuItem) {
        guard let entry = sender.representedObject as? WKBackForwardListItem else { return }
        currentPage?.webView.go(to: entry)
    }

    @objc func goToTabHistoryItem(_ sender: NSMenuItem) {
        currentPage?.historyCommand("go", ["delta": sender.tag])
    }

    // The clock lists the pages last shown in any of the instance's tabs; one a tab still shows brings that tab forward.
    @objc func showRecentPages(_ sender: Any?) {
        guard let menu = recentPagesMenu() else { return }
        let plate = historyButton.plate
        menu.popUp(positioning: nil, at: NSPoint(x: plate.minX, y: historyButton.isFlipped ? plate.maxY + 4 : plate.minY - 4), in: historyButton)
    }

    func recentPagesMenu() -> NSMenu? {
        guard let page = currentPage, let visited = page.tabs?.visited, !visited.isEmpty else { return nil }
        let menu = NSMenu()
        for entry in visited.prefix(20) {
            let item = NSMenuItem(title: entry.title.isEmpty ? entry.url : entry.title, action: #selector(openRecentPage(_:)), keyEquivalent: "")
            item.target = self
            item.representedObject = entry.url
            item.toolTip = entry.url
            menu.addItem(item)
        }
        return menu
    }

    @objc func openRecentPage(_ sender: NSMenuItem) {
        guard let path = sender.representedObject as? String, let page = currentPage, !page.historyCommand("open", ["url": path]),
              let url = URL(string: path, relativeTo: page.instance.url)?.absoluteURL, page.instance.owns(url) else { return }
        page.webView.load(URLRequest(url: url))
    }

    @objc func newTab(_ sender: Any?) { currentPage?.tabCommand("new") }

    // ⌘W closes the tab in front, and the window with its last tab or a page that draws no tabs; while another window of the
    // app has the keyboard, such as the selector, it closes that one, as it did before the window had tabs.
    @objc func closeTab(_ sender: Any?) {
        if let key = keyWindow(), key !== window, key.sheetParent !== window { return key.performClose(sender) }
        guard let page = currentPage, page.drawsTabs, (page.tabs?.count ?? 0) > 1 else {
            window?.performClose(sender)
            return
        }
        page.tabCommand("close")
    }

    @objc func reopenClosedTab(_ sender: Any?) { currentPage?.tabCommand("reopen") }
    @objc func showNextTab(_ sender: Any?) { currentPage?.tabCommand("next") }
    @objc func showPreviousTab(_ sender: Any?) { currentPage?.tabCommand("previous") }
    @objc func showTab(_ sender: NSMenuItem) { currentPage?.tabCommand("select", ["number": sender.tag]) }

    // The app keeps no settings window: the console's Appearance page holds the sidebar's look, its Desktop page the updates.
    @objc func openSettings(_ sender: Any?) {
        guard let currentPage, let window else { return }
        if !window.isVisible { bringForward(window) }
        currentPage.show(path: "settings/account/appearance")
    }

    @objc func openInBrowser(_ sender: Any?) {
        guard let url = pageAddress else { return }
        openURL(url)
    }

    @objc func copyAddress(_ sender: Any?) {
        guard let url = pageAddress else { return }
        pasteboard.clearContents()
        pasteboard.setString(url.absoluteString, forType: .string)
    }

    @objc func printPage(_ sender: Any?) {
        guard let page = currentPage, let window else { return }
        let operation = page.webView.printOperation(with: NSPrintInfo.shared)
        // WKWebView prints blank pages unless the operation's view has a frame of its own.
        operation.view?.frame = page.webView.bounds
        runPrint(operation, window)
    }

    @objc func showFind(_ sender: Any?) {
        guard currentPage != nil else { return }
        findBar.show(with: findBar.text.isEmpty ? findPasteboard.string(forType: .string) : nil)
    }

    @objc func findNext(_ sender: Any?) { findAgain(backwards: false) }
    @objc func findPrevious(_ sender: Any?) { findAgain(backwards: true) }

    // As in Safari, Find Next works with the bar closed: it opens on the text last searched for, in this app or another.
    private func findAgain(backwards: Bool) {
        guard currentPage != nil else { return }
        if !findBar.isShown { findBar.show(with: findPasteboard.string(forType: .string), searching: false) }
        if backwards { findBar.findPrevious(nil) } else { findBar.findNext(nil) }
    }

    private var hasFindText: Bool {
        !findBar.text.isEmpty || findPasteboard.string(forType: .string)?.isEmpty == false
    }

    @objc func useSelectionForFind(_ sender: Any?) {
        currentPage?.webView.evaluateJavaScript("String(window.getSelection() || '')") { [weak self] value, _ in
            guard let self, let text = (value as? String)?.trimmingCharacters(in: .whitespacesAndNewlines), !text.isEmpty else { return }
            self.findPasteboard.clearContents()
            self.findPasteboard.setString(text, forType: .string)
            self.findBar.show(with: text)
        }
    }

    var isShowingInstance: Bool { (window?.isVisible ?? false) && currentPage != nil }

    private var isFrontmost: Bool {
        guard isShowingInstance, let window else { return false }
        return isInFront(window)
    }

    // A narrow window shows the console's phone bar, whose menu opens over the page instead of a sidebar beside it.
    private var isWide: Bool {
        ChromeLayout.isWide(width: root.bounds.width, zoom: currentPage?.webView.pageZoom ?? 1)
    }

    var menuState: MenuState {
        MenuState(page: isFrontmost ? currentPage : nil, wide: isWide, findText: hasFindText)
    }

    // Settings are the one command that brings a closed window back; with the selector open there is no page to come back to.
    private var settingsReopenWindow: Bool {
        currentPage != nil && window?.isVisible == false && store.location != .selector
    }

    func validateMenuItem(_ item: NSMenuItem) -> Bool {
        if item.action == #selector(openSettings(_:)), settingsReopenWindow { return true }
        let state = menuState
        if item.action == #selector(toggleSidebar(_:)) { item.title = state.sidebarTitle }
        return state.enables(item.action)
    }
}

struct MenuState: Equatable {
    var instance = false
    var mode: InstancePage.Mode = .loading
    var failed = false
    var canGoBack = false
    var canGoForward = false
    // The console's tabs, none for a page that draws none, and how many it can bring back.
    var tabs = 0
    var closedTabs = 0
    var sidebarShown = false
    var zoom: CGFloat = 1
    var findText = false

    var sidebarTitle: String {
        instance && mode == .console && sidebarShown ? String(localized: "Hide Sidebar") : String(localized: "Show Sidebar")
    }

    private var showsPage: Bool { instance && !failed && mode != .loading }

    func enables(_ action: Selector?) -> Bool {
        switch action {
        case #selector(MainWindowController.goBack(_:)): instance && canGoBack
        case #selector(MainWindowController.goForward(_:)): instance && canGoForward
        case #selector(MainWindowController.toggleSidebar(_:)): instance && !failed && mode == .console
        case #selector(MainWindowController.reloadPage(_:)), #selector(MainWindowController.reloadPageFromOrigin(_:)),
             #selector(MainWindowController.openInBrowser(_:)), #selector(MainWindowController.copyAddress(_:)),
             #selector(MainWindowController.openSettings(_:)), #selector(MainWindowController.goToHistoryItem(_:)),
             #selector(MainWindowController.goToTabHistoryItem(_:)), #selector(MainWindowController.openRecentPage(_:)):
            instance
        case #selector(MainWindowController.newTab(_:)), #selector(MainWindowController.showTab(_:)): tabs > 0
        case #selector(MainWindowController.showNextTab(_:)), #selector(MainWindowController.showPreviousTab(_:)): tabs > 1
        case #selector(MainWindowController.reopenClosedTab(_:)): tabs > 0 && closedTabs > 0
        case #selector(MainWindowController.zoomIn(_:)): showsPage && Zoom.step(zoom, by: 1) != zoom
        case #selector(MainWindowController.zoomOut(_:)): showsPage && Zoom.step(zoom, by: -1) != zoom
        case #selector(MainWindowController.actualSize(_:)): showsPage && zoom != 1
        case #selector(MainWindowController.printPage(_:)), #selector(MainWindowController.showFind(_:)),
             #selector(MainWindowController.useSelectionForFind(_:)):
            showsPage
        case #selector(MainWindowController.findNext(_:)), #selector(MainWindowController.findPrevious(_:)): showsPage && findText
        default: true
        }
    }
}

extension MenuState {
    @MainActor
    init(page: InstancePage?, wide: Bool, findText: Bool) {
        guard let page else { return }
        instance = true
        mode = page.mode
        failed = page.problem != nil
        if page.drawsTabs, let tabs = page.tabs {
            canGoBack = !tabs.back.isEmpty
            canGoForward = !tabs.forward.isEmpty
            self.tabs = tabs.count
            closedTabs = tabs.closed
        } else {
            canGoBack = page.webView.canGoBack
            canGoForward = page.webView.canGoForward
        }
        sidebarShown = wide && page.hasFrame && !page.sidebarCollapsed
        zoom = page.webView.pageZoom
        self.findText = findText
    }
}

@MainActor
final class RootView: NSView {
    var onLayout: () -> Void = {}

    // The chrome's constraints change with the window's width; set during this pass, they still count for it.
    override func layout() {
        onLayout()
        super.layout()
    }
}

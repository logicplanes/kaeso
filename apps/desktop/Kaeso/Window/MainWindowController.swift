import AppKit
import Combine
import SwiftUI
import WebKit

@MainActor
final class MainWindowController: NSWindowController, NSWindowDelegate, NSMenuItemValidation, InstancePageDelegate {
    let store: InstanceStore
    let appearance: AppearanceSettings
    let updates: UpdateChoice?
    private let checkForUpdates: @MainActor () -> Void
    typealias PageMaker = @MainActor (Instance, ShellGeometry, ShellAppearance, ShellUpdates?, UserDefaults, URL?) -> InstancePage

    var onSwitchInstance: () -> Void = {}
    var onOpenInstance: (UUID) -> Void = { _ in }
    var locals: LocalInstances? {
        didSet {
            locals?.host.$installs
                .sink { [weak self] _ in
                    DispatchQueue.main.async { self?.placePages() }
                }
                .store(in: &subscriptions)
        }
    }
    var openURL: (URL) -> Void = { NSWorkspace.shared.open($0) }
    var pasteboard = NSPasteboard.general
    var findPasteboard = NSPasteboard(name: .find)
    var runPrint: (NSPrintOperation, NSWindow) -> Void = { $0.runModal(for: $1, delegate: nil, didRun: nil, contextInfo: nil) }
    // Commands act on the page only while its window is in front: with the selector or a sign-in popup on top they would
    // reach a page the person isn't looking at.
    var isInFront: (NSWindow) -> Bool = { $0.isMainWindow || $0.isKeyWindow }
    var bringForward: (NSWindow) -> Void = { $0.makeKeyAndOrderFront(nil) }
    private let memory: PageMemory
    private let defaults: UserDefaults
    private let makeInstancePage: PageMaker
    private let root = RootView()
    private let background = NSVisualEffectView()
    private let veil = VeilView()
    private let placeholder = PagePlaceholder()
    private let stage = NSView()
    // The app's own page for an install on this Mac, in the card where its console stands later. It stays over the console
    // until that shows, so one follows the other without an empty window between them.
    private let cover = NSView()
    private(set) var local: LocalPage.Subject?
    private var failedBefore = false
    private let progress = LoadProgressBar()
    private let dragBand = TitlebarDragView()
    private let toolbar = NSToolbar(identifier: "app.kaeso.window")
    private let address = AddressLabel()
    private let findBar = FindBar()
    private var findGeneration = 0
    private var findWatch = 0
    private weak var findWatched: InstancePage?
    private weak var findHighlighted: InstancePage?
    private lazy var sidebarButton = TitlebarButton(icon: .sidebar18, label: String(localized: "Show Sidebar"), shortcut: "⌃⌘S", target: self, action: #selector(toggleSidebar(_:)))
    private lazy var backButton = TitlebarButton(icon: .chevronLeft18, label: String(localized: "Back"), shortcut: "⌘[", target: self, action: #selector(goBack(_:)))
    private lazy var forwardButton = TitlebarButton(icon: .chevronRight18, label: String(localized: "Forward"), shortcut: "⌘]", target: self, action: #selector(goForward(_:)))
    private lazy var controls = [sidebarButton, backButton, forwardButton]
    private var controlsAlpha: CGFloat = 1
    private var controlPlaces: [(leading: NSLayoutConstraint, center: NSLayoutConstraint)] = []
    private var addressCenter: NSLayoutConstraint!
    private var addressLeading: NSLayoutConstraint!
    private var addressMiddle: NSLayoutConstraint!
    private var stageEdges: (leading: NSLayoutConstraint, trailing: NSLayoutConstraint, top: NSLayoutConstraint, bottom: NSLayoutConstraint)!
    private var bandHeight: NSLayoutConstraint!
    private var pages: [UUID: InstancePage] = [:]
    private var sent: [UUID: ShellState] = [:]
    private var known: Set<UUID>
    private var recent: [UUID] = []
    private(set) var currentPage: InstancePage?
    private var currentSnapshot: PageSnapshot?
    // Whether each instance's console has a rail, as its sidebar last told; its other pages leave room for one or don't.
    private var rails: [UUID: PageSnapshot.Rail] = [:]
    private var loadObservations: [NSKeyValueObservation] = []
    private var titlebar = TitlebarMetrics.usual
    private var layout = ChromeLayout.make(zoom: 1, titlebar: 0)
    private var changingFullScreen = false
    private var closesAfterFullScreen = false
    private var fullScreen = false
    private var groundShows = false
    private(set) var placementQueued = false
    private var placeholderShown = false
    var reducesMotion: () -> Bool = { NSWorkspace.shared.accessibilityDisplayShouldReduceMotion }
    private var cardPlace: CardPlace?
    private(set) var glide: CardGlide?
    private weak var leaving: InstancePage?
    private weak var entering: InstancePage?
    private var pageDrew = false
    private var addressShown = false
    private var addressFades: Float = 0
    private var subscriptions: Set<AnyCancellable> = []
    private let browserSignIn = BrowserSignIn()
    let frameKeeper: WindowFrameKeeper

    private static let keptPages = 4

    // Where the card starts: after the rail, or, where nothing stands in the rail's place, in its room too.
    private struct CardPlace: Equatable {
        var whole: Bool
        var start: CGFloat
    }

    private struct ShellState: Equatable {
        var geometry: ShellGeometry
        var appearance: ShellAppearance
        var updates: ShellUpdates?
        var install: ShellInstall?
        var active: Bool
        var bare: Bool
    }

    init(
        store: InstanceStore,
        appearance: AppearanceSettings,
        updates: UpdateChoice? = nil,
        checkForUpdates: @escaping @MainActor () -> Void = {},
        defaults: UserDefaults = .standard,
        makePage: @escaping PageMaker = { InstancePage(instance: $0, geometry: $1, appearance: $2, updates: $3, defaults: $4, start: $5) }
    ) {
        self.store = store
        self.appearance = appearance
        self.updates = updates
        self.checkForUpdates = checkForUpdates
        self.defaults = defaults
        memory = PageMemory(defaults: defaults)
        memory.forgetTabs()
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
        NSWorkspace.shared.notificationCenter.publisher(for: NSWorkspace.accessibilityDisplayOptionsDidChangeNotification)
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
        root.addSubview(placeholder)
        placeholder.isHidden = true
        address.isHidden = true
        address.alphaValue = 0

        for view in [stage, dragBand, address] as [NSView] {
            view.translatesAutoresizingMaskIntoConstraints = false
        }
        root.addSubview(stage)
        root.addSubview(cover)
        root.addSubview(progress)
        root.addSubview(dragBand)
        root.addSubview(address)
        for button in controls {
            root.addSubview(button)
            controlPlaces.append((button.leadingAnchor.constraint(equalTo: root.leadingAnchor), button.centerYAnchor.constraint(equalTo: root.topAnchor)))
        }
        // The toolbar lays the window out before the first placement; the find bar's own constraints need its width by then.
        findBar.setFrameSize(FindBar.size)
        root.addSubview(findBar)
        addressCenter = address.centerYAnchor.constraint(equalTo: root.topAnchor)
        addressLeading = address.leadingAnchor.constraint(greaterThanOrEqualTo: root.leadingAnchor)
        addressMiddle = address.centerXAnchor.constraint(equalTo: root.centerXAnchor)
        addressMiddle.priority = .defaultHigh
        bandHeight = dragBand.heightAnchor.constraint(equalToConstant: 0)
        stageEdges = (
            stage.leadingAnchor.constraint(equalTo: root.leadingAnchor),
            root.trailingAnchor.constraint(equalTo: stage.trailingAnchor),
            stage.topAnchor.constraint(equalTo: root.topAnchor),
            root.bottomAnchor.constraint(equalTo: stage.bottomAnchor)
        )
        stage.wantsLayer = true
        stage.layer?.cornerCurve = .continuous
        NSLayoutConstraint.activate(controlPlaces.flatMap { [$0.leading, $0.center] } + [
            stageEdges.leading, stageEdges.trailing, stageEdges.top, stageEdges.bottom,
            dragBand.leadingAnchor.constraint(equalTo: root.leadingAnchor),
            dragBand.trailingAnchor.constraint(equalTo: root.trailingAnchor),
            dragBand.topAnchor.constraint(equalTo: root.topAnchor),
            bandHeight,
            addressCenter,
            addressLeading,
            addressMiddle,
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
        if let close = window.standardWindowButton(.closeButton) {
            close.postsFrameChangedNotifications = true
            NotificationCenter.default.publisher(for: NSView.frameDidChangeNotification, object: close)
                .sink { [weak self] _ in self?.schedulePlacement() }
                .store(in: &subscriptions)
        }
        root.onLayout = { [weak self] in self?.placeAll() }
        root.onAppearance = { [weak self] in self?.applyLook() }
        refresh()
    }

    // An empty unified toolbar gives the window the title bar of Safari and Finder: AppKit sets the window buttons for its height
    // on each macOS. Kaeso's own buttons stand on their centre line, among the page's.
    private func addToolbar(to window: NSWindow) {
        toolbar.displayMode = .iconOnly
        toolbar.allowsUserCustomization = false
        if #available(macOS 15.0, *) { toolbar.allowsDisplayModeCustomization = false }
        window.toolbarStyle = .unified
        window.toolbar = toolbar
        window.layoutIfNeeded()
        readTitlebar()
    }

    private func instancesChanged(_ list: [Instance]) {
        let ids = Set(list.map(\.id))
        for id in known.subtracting(ids) {
            memory.forget(id)
            Zoom.forget(id, in: defaults)
        }
        known = ids
        for (id, page) in pages where list.first(where: { $0.id == id })?.url != page.instance.url { discard(id) }
        if case .install(let id) = local, !ids.contains(id) { leaveLocal() }
        if currentPage != nil || local != nil { refreshChrome() }
        DispatchQueue.main.async { [weak self] in self?.placePages() }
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
        guard waitsForPage, let snapshot = currentSnapshot, snapshot.console else { return 0 }
        return CGFloat(snapshot.sidebarWidth) * page.webView.pageZoom
    }

    // What stands on the window's left: the console's sidebar, or how it was when the instance last showed it, while the page
    // loads. Without a console, such as on a sign-in page or without a connection, nothing stands there, and the card has the
    // rail's room too; the buttons on the title bar stay where the console's are. Where the console has no rail, a window without
    // a console shows its page alone, and so does a narrow one, also while nobody knows yet whether it has.
    private var beside: (width: CGFloat, rail: Bool)? {
        // The app's own pages have no rail and nothing that leads to one, so their card stands in the window's middle.
        if local != nil { return (Card.inset, true) }
        guard chromeInput.console else {
            let card = self.card(of: currentPage?.instance.id)
            guard card == .always || card == .wide && isWide else { return nil }
            // A console that loads again has no sidebar for a moment, and its page can't say yet that it won't have one.
            return (currentPage?.mode == .publicPage && currentPage?.shellFrame.bare == false ? railWidth : Card.inset, true)
        }
        let shown = currentPage.flatMap { $0.mode == .console ? $0.shellFrame.rail : nil }
        let rail = shown ?? (currentSnapshot?.rail == .present)
        guard sidebarWidth > 0, rail || isWide else { return nil }
        // What was reported last can be from a wider window, whose panel has no room in this one.
        return rail && !docksPanel ? (railWidth, true) : (sidebarWidth, rail)
    }

    private func card(of instance: UUID?) -> ShellGeometry.ShowsCard {
        // An install the app runs itself is new enough to have a rail.
        let isLocal = instance.flatMap { store[$0]?.install } != nil
        var rail = instance.flatMap { rails[$0] } ?? .unknown
        if rail == .unknown, isLocal { rail = .present }
        return switch rail {
        case .present: .always
        case .unknown: .wide
        case .absent: .never
        }
    }

    private var railWidth: CGFloat { ChromeLayout.make(zoom: chromeInput.zoom, titlebar: band).rail }

    private var pageFrame: NSRect {
        guard let beside, beside.rail else { return ChromeLayout.page(in: root.bounds, sidebar: beside?.width ?? 0) }
        return layout.card(in: root.bounds, beside: beside.width)
    }

    // The whole card, the console's panel and page together.
    private var cardFrame: NSRect? { cardStart.map { layout.card(in: root.bounds, beside: $0.start) } }

    private var cardStart: CardPlace? {
        guard let beside, beside.rail else { return nil }
        return beside.width < railWidth ? CardPlace(whole: true, start: beside.width) : CardPlace(whole: false, start: railWidth)
    }

    private func placeAll() {
        readTitlebar()
        let input = chromeInput
        let next = ChromeLayout.make(zoom: input.zoom, titlebar: band)
        if next != layout { layout = next }
        let moves = moveCard()
        let controlsEnd = placeControls()
        if addressCenter.constant != band / 2 { addressCenter.constant = band / 2 }
        let middle = (cardFrame ?? pageFrame).midX - root.bounds.midX
        if addressMiddle.constant != middle { addressMiddle.constant = middle }
        let after = controlsEnd + gaps.page
        if addressLeading.constant != after { addressLeading.constant = after }
        if bandHeight.constant != band { bandHeight.constant = band }
        placeStage()
        if groundShows != (beside != nil) { applyLook() }
        placePlaceholder()
        if local != nil, cover.frame != pageFrame { cover.frame = pageFrame }
        placeOverlays()
        if moves { carryCard() }
        placePages()
    }

    // The card goes to its next place in one movement, and on from where it is when it turns round on the way. Where only its
    // measure changes, as with the zoom, or the window itself is on its way, it is simply there.
    private func moveCard() -> Bool {
        let next = cardStart
        // An empty window has no card yet that could go anywhere.
        guard next != cardPlace, cardPlace != nil || currentPage != nil || local != nil else { return false }
        let last = cardPlace
        cardPlace = next
        let now = CACurrentMediaTime()
        guard let last, let next, last.whole != next.whole, animates, !changingFullScreen, window?.inLiveResize == false else {
            glide = nil
            for layer in carried { CardGlide.stop(layer) }
            return false
        }
        glide = CardGlide(from: glide?.edge(at: now) ?? last.start, to: next.start, announced: now)
        return true
    }

    private var carried: [CALayer?] { [address.layer, stage.layer, cover.layer, progress.layer, currentPage?.problemLayer] + placeholder.carried }

    private func carryCard() {
        guard let glide else { return }
        // The name goes with the card, so it fades out while the console comes and in while it leaves.
        address.isHidden = false
        CATransaction.begin()
        // This may come a millisecond before the clock says so. A movement that took over from this one still needs the name.
        CATransaction.setCompletionBlock { [weak self] in
            MainActor.assumeIsolated {
                guard let self, self.glide == nil || self.glide == glide else { return }
                self.address.isHidden = !self.addressShown
            }
        }
        glide.carry(address.layer, as: .words)
        glide.fade(address.layer, from: addressFades, to: addressShown ? 1 : 0)
        CATransaction.commit()
        glide.carry(progress.layer, as: .card)
        glide.carry(cover.layer, as: local == nil ? .wordsLeaving : .words)
        if stage.layer?.masksToBounds == true { glide.carry(stage.layer, as: .window) }
        glide.carry(currentPage?.problemLayer, as: .words)
        placeholder.carry(glide)
    }

    // A page draws its card itself. One that shows only now, or gives way to another, takes part in the movement of the window's.
    private func followCard() {
        let draws = currentPage.map { ($0.mode == .console || $0.mode == .publicPage) && $0.problem == nil } ?? false
        defer {
            pageDrew = draws
            leaving = nil
        }
        let way = glide.flatMap { $0.isOver(at: CACurrentMediaTime()) ? nil : $0 }
        if let way { leaving?.follow(way, leaves: true) }
        guard let page = currentPage else { return }
        guard page === entering else {
            if draws, !pageDrew { page.follow(way, leaves: false) }
            return
        }
        // One that comes back from the background may take a moment to wake, and would show the card at its end or where it was
        // when it left. So it shows once it has its place in the movement; the page before it carries the card until then.
        guard draws, way != nil || page.isAway else { return enter(page) }
        page.follow(way, leaves: false) { [weak self] in self?.enter(page) }
        Task { [weak self] in
            try? await Task.sleep(for: .milliseconds(200))
            self?.enter(page)
        }
    }

    private func schedulePlacement() {
        guard !placementQueued else { return }
        placementQueued = true
        DispatchQueue.main.async { [weak self] in
            self?.placementQueued = false
            self?.placeAll()
        }
    }

    // During the move into or out of full screen the window buttons are on their way between windows; the bar keeps what it was,
    // and in full screen, where they slide in with the menu bar, everything stays where it stands in the window.
    private func readTitlebar() {
        guard !changingFullScreen, !fullScreen, let window, let metrics = TitlebarMetrics.read(from: window) else { return }
        titlebar = metrics
    }

    private var band: CGFloat { titlebar.height }

    // Where Kaeso's buttons start after the window's own: where AppKit puts a toolbar's first item.
    private var controlsStart: CGFloat { titlebar.end + SystemWindow.itemGap + gaps.sidebar }

    // The room the page leaves on the title bar for the window's controls, all of them, as the console shows them.
    private var leading: CGFloat { controlsStart + gaps.width + gaps.page }

    private var gaps: Titlebar.Gaps { beside?.rail == true ? .rail : .usual }

    // All three follow the window's own buttons and never move with the panel. Beside the sidebar of a console without a rail,
    // back and forward end where its rows end.
    private func placeControls() -> CGFloat {
        let size = Titlebar.buttonSize
        let start = controlsStart
        var history = start + size + gaps.back
        if let beside, !beside.rail {
            let rowEnd = beside.width - Titlebar.rowEnd * layout.zoom
            history = max(history, (rowEnd - 1.5 * size - gaps.forward).rounded())
        }
        let starts = [start, history, history + size + gaps.forward].map { $0.rounded() }
        for (place, x) in zip(controlPlaces, starts) {
            if place.leading.constant != x { place.leading.constant = x }
            if place.center.constant != band / 2 { place.center.constant = band / 2 }
        }
        return starts[2] + size
    }

    // The console and its public pages draw their card themselves (shell.css), so nothing resizes when one follows the other.
    // Another site's page and a problem get theirs from the window.
    private func placeStage() {
        let page = currentPage
        let card = beside?.rail == true && (page?.mode == .foreign || page?.problem != nil)
        let frame = card ? pageFrame : root.bounds
        // The words of a problem that is over leave from where they stood.
        let words = card ? root.bounds : cardFrame ?? root.bounds
        page?.problemMargins = NSEdgeInsets(top: root.bounds.height - words.maxY, left: words.minX, bottom: words.minY, right: root.bounds.width - words.maxX)
        let edges = [
            (stageEdges.leading, frame.minX), (stageEdges.trailing, root.bounds.width - frame.maxX),
            (stageEdges.top, root.bounds.height - frame.maxY), (stageEdges.bottom, frame.minY),
        ]
        for (edge, value) in edges where edge.constant != value { edge.constant = value }
        stage.layer?.masksToBounds = card
        stage.layer?.cornerRadius = card ? Card.radius : 0
        let bar = band - stageEdges.top.constant
        for page in pages.values where page.titlebarHeight != bar { page.titlebarHeight = bar }
    }

    // Under a problem or another site's page the placeholder is their card.
    private func placePlaceholder() {
        let page = currentPage
        // Beside a rail the console's panel and page are one card, so the whole of it stands there while they load.
        placeholder.pageFrame = cardFrame ?? pageFrame
        placeholder.pageColor = panelColor
        placeholder.look = beside == nil ? .plain : beside?.rail == true ? .card : .parted
        guard waitsForPage || page == nil || page?.mode == .foreign || page?.problem != nil else {
            hidePlaceholder()
            return
        }
        if !placeholderShown {
            placeholderShown = true
            placeholder.alphaValue = 1
            placeholder.isHidden = false
        }
        if waitsForPage, local == nil, let page { placeholder.startWaiting(for: page.instance.host) } else { placeholder.stopWaiting() }
    }

    // The solid ground the card lies on, --shell-ground in shell.css.
    private static let ground = NSColor(name: nil) {
        $0.bestMatch(from: [.aqua, .darkAqua]) == .darkAqua ? NSColor(srgbRed: 27 / 255, green: 27 / 255, blue: 28 / 255, alpha: 1) : NSColor(srgbRed: 242 / 255, green: 242 / 255, blue: 243 / 255, alpha: 1)
    }
    // The console's page, until it has told its colour.
    private static let consoleGround = NSColor(name: nil) { $0.bestMatch(from: [.aqua, .darkAqua]) == .darkAqua ? .black : .white }
    private var panelColor: NSColor { currentPage?.panelColor ?? currentSnapshot?.panelColor ?? Self.consoleGround }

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

    // The loading bar and the find bar sit under the title bar's row, the bar between the page's round corners.
    private func placeOverlays() {
        let page = pageFrame
        let top = root.bounds.height - layout.titlebar
        let end = beside?.rail == true ? min(Card.radius, page.width / 2) : 0
        let start = page.minX > railWidth ? 0 : end
        let bar = NSRect(x: page.minX + start, y: top - 2, width: page.width - start - end, height: 2).integral
        if progress.frame != bar { progress.frame = bar }
        let size = FindBar.size
        let find = NSRect(x: page.maxX - size.width - 12, y: top - 10 - size.height, width: size.width, height: size.height).integral
        if findBar.frame != find { findBar.frame = find }
    }

    private func geometry(of instance: UUID, zoom: CGFloat) -> ShellGeometry {
        var geometry = ChromeLayout.make(zoom: zoom, titlebar: band).geometry(leading: leading, card: card(of: instance))
        geometry.still = reducesMotion()
        return geometry
    }

    private func placePages() {
        address.inFront = window.map(isInFront) ?? true
        for page in pages.values { sync(page) }
    }

    private func sync(_ page: InstancePage) {
        let id = page.instance.id
        let next = ShellState(geometry: geometry(of: id, zoom: page.webView.pageZoom), appearance: appearance.shellState, updates: updates?.shellState, install: locals?.install(of: id), active: window.map(isInFront) ?? true, bare: !page.recovery.expectsConsole)
        let last = sent[id]
        guard last != next else { return }
        if last?.geometry != next.geometry { page.place(next.geometry) }
        if last?.appearance != next.appearance { page.apply(next.appearance) }
        if last?.updates != next.updates, let choice = next.updates { page.apply(choice) }
        if last?.install != next.install { page.apply(next.install) }
        if last?.active != next.active { page.dim(!next.active) }
        page.refreshShellScript(geometry: next.geometry, appearance: next.appearance, updates: next.updates, install: next.install, active: next.active, bare: next.bare)
        sent[id] = next
    }

    private func applyLook() {
        let amount = appearance.transparency
        let rail = beside?.rail == true
        let panel = rail ? Self.ground : panelColor
        for button in controls { button.quiet = rail }
        // The desktop shows through the material of a window with a sidebar. One without is the page's own ground alone.
        groundShows = beside != nil
        let through = appearance.effective == .translucent && groundShows
        background.isHidden = !through
        background.alphaValue = Translucency.materialAlpha(amount)
        veil.color = panel
        veil.amount = through ? Translucency.veil(amount) : 1
    }

    private func refreshChrome() {
        let page = currentPage
        let mode = page?.mode ?? .loading
        let failed = page?.problem != nil
        // The buttons stay on the title bar whatever page of an instance shows, so it never stands empty; one that has nothing to
        // do is off.
        sidebarButton.isEnabled = mode == .console && !failed
        let state = MenuState(page: page, findText: false)
        sidebarButton.relabel(state.sidebarTitle)
        showControls(local != nil ? 0 : page?.mode == .console && page?.shellFrame.covered == true ? 0.4 : 1)
        backButton.isEnabled = state.canGoBack
        forwardButton.isEnabled = state.canGoForward
        showAddress(of: mode == .foreign || mode == .publicPage && page?.shellFrame.bare == true ? page : nil)
        dragBand.isHidden = mode == .console || mode == .publicPage
        let name = if case .install(let id) = local { store[id]?.name } else { page.map { store[$0.instance.id]?.name ?? $0.instance.name } }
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

    // Under a dialog the buttons on the page's line step back with the page. They still work, as the window's own do. On the
    // app's own pages there is no sidebar and no history yet, so they leave.
    private func showControls(_ alpha: CGFloat) {
        guard controlsAlpha != alpha else { return }
        controlsAlpha = alpha
        for button in controls where alpha > 0 { button.isHidden = false }
        NSAnimationContext.runAnimationGroup { context in
            context.duration = animates ? 0.15 : 0
            for button in controls { button.animator().alphaValue = alpha }
        } completionHandler: { [weak self] in
            MainActor.assumeIsolated {
                guard let self, self.controlsAlpha == 0 else { return }
                for button in self.controls { button.isHidden = true }
            }
        }
    }

    private func showAddress(of page: InstancePage?) {
        if let page {
            address.host = page.foreignHost ?? page.instance.host
            address.secure = page.webView.url?.scheme == "https"
        }
        addressFades = address.isHidden ? 0 : address.layer?.presentation()?.opacity ?? Float(address.alphaValue)
        addressShown = page != nil
        address.alphaValue = addressShown ? 1 : 0
        hideAddress()
    }

    private func hideAddress() {
        let fading = glide?.isOver(at: CACurrentMediaTime()) == false
        address.isHidden = !addressShown && !fading
    }

    private var animates: Bool { window?.isVisible == true && !reducesMotion() }

    func windowDidResize(_ notification: Notification) { placeAll() }
    func windowDidChangeBackingProperties(_ notification: Notification) { placeAll() }

    // What the page and the window's own text put on the title bar dims behind another window, as the buttons there do.
    func windowDidBecomeKey(_ notification: Notification) { placePages() }
    func windowDidResignKey(_ notification: Notification) { placePages() }
    func windowDidBecomeMain(_ notification: Notification) { placePages() }
    func windowDidResignMain(_ notification: Notification) { placePages() }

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

    // On a screen of another width than the window the sidebar's panel may hide or come back, so the page measures it again.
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

    func show(_ id: UUID, setup: SetupLink? = nil, remembered: Bool = true) {
        guard let instance = store[id] else { return }
        if remembered { store.open(id) }
        currentSnapshot = memory[id]
        if setup != nil { discard(id) }
        let page = pages[id] ?? makePage(instance, start: setup?.url)
        recent.removeAll { $0 == id }
        recent.insert(id, at: 0)
        while recent.count > Self.keptPages, let old = recent.last { discard(old) }
        present(page)
        uncover(for: page)
        refresh()
        root.layoutSubtreeIfNeeded()
        followCard()
    }

    func show(_ subject: LocalPage.Subject, remembered: Bool = true) {
        guard let locals else { return }
        if case .install(let id) = subject {
            if remembered { store.open(id) }
            currentSnapshot = memory[id]
            discard(id)
        } else {
            currentSnapshot = nil
        }
        if findBar.isShown { findBar.close(nil) }
        let previous = currentPage
        currentPage = nil
        entering = nil
        loadObservations = []
        loadingChanged()
        if local != subject || cover.subviews.isEmpty { lay(LocalPage(subject: subject, locals: locals, store: store) { [weak self] in self?.onSwitchInstance() }) }
        local = subject
        refresh()
        fade(cover, to: 1)
        leavePages()
        leaving = previous
        followCard()
        window?.makeFirstResponder(cover.subviews.last)
    }

    private func lay(_ page: LocalPage) {
        let view = NSHostingView(rootView: page)
        view.sizingOptions = []
        view.safeAreaRegions = []
        view.frame = cover.bounds
        view.autoresizingMask = [.width, .height]
        if local == nil { cover.alphaValue = 0 }
        cover.subviews.forEach { $0.removeFromSuperview() }
        cover.addSubview(view)
    }

    private func leaveLocal() {
        guard local != nil else { return }
        local = nil
        refresh()
        fade(cover, to: 0) { [weak self] in
            guard let self, self.local == nil else { return }
            self.cover.subviews.forEach { $0.removeFromSuperview() }
        }
    }

    private func uncover(for page: InstancePage) {
        if page.mode != .loading || page.problem != nil { leaveLocal() }
    }

    private func fade(_ view: NSView, to alpha: CGFloat, then done: @escaping @MainActor () -> Void = {}) {
        NSAnimationContext.runAnimationGroup { context in
            context.duration = animates ? 0.18 : 0
            context.timingFunction = CAMediaTimingFunction(name: .easeOut)
            view.animator().alphaValue = alpha
        } completionHandler: {
            MainActor.assumeIsolated(done)
        }
    }

    private func makePage(_ instance: Instance, start: URL? = nil) -> InstancePage {
        let zoom = Zoom.level(for: instance.id, in: defaults)
        rails[instance.id] = memory[instance.id]?.knownRail
        let geometry = geometry(of: instance.id, zoom: zoom)
        let state = appearance.shellState
        let choice = updates?.shellState
        let page = makeInstancePage(instance, geometry, state, choice, defaults, start ?? memory.takeRelaunch(for: instance.id))
        page.titlebarHeight = band
        page.delegate = self
        pages[instance.id] = page
        sent[instance.id] = ShellState(geometry: geometry, appearance: state, updates: choice, active: true, bare: false)
        page.recovery.expectsConsole = memory[instance.id]?.console ?? false
        sync(page)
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
        entering = page
        leaving = previous
        if findBar.isShown { findBar.close(nil) }
        observeLoading(page)
        page.translatesAutoresizingMaskIntoConstraints = false
        if page.superview !== stage { page.alphaValue = 0 }
        stage.addSubview(page)
        NSLayoutConstraint.activate([
            page.leadingAnchor.constraint(equalTo: stage.leadingAnchor),
            page.trailingAnchor.constraint(equalTo: stage.trailingAnchor),
            page.topAnchor.constraint(equalTo: stage.topAnchor),
            page.bottomAnchor.constraint(equalTo: stage.bottomAnchor),
        ])
        window?.makeFirstResponder(page.webView)
    }

    private func enter(_ page: InstancePage) {
        guard page === entering else { return }
        entering = nil
        fade(page, to: 1)
        leavePages()
    }

    private func leavePages() {
        for case let page as InstancePage in stage.subviews where page !== currentPage {
            fade(page, to: 0) { [weak self] in if self?.currentPage !== page { page.removeFromSuperview() } }
        }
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
        let frame = page.shellFrame
        guard page.revealed, page.problem == nil, page.mode == .console || page.mode == .publicPage && frame.bare else { return }
        let known = page === currentPage ? currentSnapshot : memory[page.instance.id]
        // Only a sidebar tells, shown or hidden; without one the instance keeps what is known of its console.
        let rail: PageSnapshot.Rail = if frame.rail {
            .present
        } else if frame.collapsed || frame.sidebarWidth > 0 {
            .absent
        } else {
            known?.knownRail ?? .unknown
        }
        let snapshot = PageSnapshot(console: page.mode == .console, sidebarWidth: frame.sidebarWidth, rail: rail, panel: frame.panel, theme: page.theme)
        page.recovery.expectsConsole = snapshot.console
        rails[page.instance.id] = rail
        if page === currentPage {
            guard currentSnapshot != snapshot else { return }
            currentSnapshot = snapshot
        }
        memory.remember(snapshot, for: page.instance.id)
    }

    func prepareForRelaunch() {
        frameKeeper.save()
        if let page = currentPage, let url = page.webView.url, page.instance.owns(url), SetupLink(url.absoluteString, of: page.instance.url) == nil {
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
        if page.needsSetupLink { locals?.needsSetupLink(page.instance.id) }
        guard page === currentPage else { return }
        if local != nil { uncover(for: page) }
        refresh()
        followCard()
        loadingChanged()
        let failed = page.problem != nil
        if failed, !failedBefore, let locals { Task { await locals.reconsider(page.instance.id) } }
        failedBefore = failed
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

    func page(_ page: InstancePage, updatesItsInstallAutomatically automatic: Bool) {
        locals?.updates(page.instance.id, automatically: automatic)
    }

    func pageUpdatesItsInstall(_ page: InstancePage) {
        if page === currentPage { locals?.update(page.instance.id) }
    }

    func pageRequestsSwitch(_ page: InstancePage) {
        if page === currentPage { onSwitchInstance() }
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

    private func historyMenu(back: Bool) -> NSMenu? {
        guard let page = currentPage else { return nil }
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
        // The link that sets up a new install works for whoever holds it, so it stays out of the pasteboard and other apps.
        if let url = page.webView.url, page.instance.owns(url), SetupLink(url.absoluteString, of: page.instance.url) == nil { return url }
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

    @objc func toggleSidebar(_ sender: Any?) {
        currentPage?.toggleSidebar(byPointer: sender is TitlebarButton && NSApp.currentEvent?.type == .leftMouseUp)
    }

    @objc func goBack(_ sender: Any?) { currentPage?.webView.goBack() }
    @objc func goForward(_ sender: Any?) { currentPage?.webView.goForward() }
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

    var isShowingInstance: Bool { (window?.isVisible ?? false) && (currentPage != nil || local != nil) }

    var shownInstance: UUID? {
        if case .install(let id) = local { id } else { currentPage?.instance.id }
    }

    var haltedInstall: UUID? {
        if case .install(let id) = local, currentPage == nil { id } else { nil }
    }

    private var isFrontmost: Bool {
        guard isShowingInstance, let window else { return false }
        return isInFront(window) || window.attachedSheet != nil
    }

    // Wide enough for a sidebar without a rail; below it such a console has a phone bar, whose menu opens over the page.
    private var isWide: Bool {
        ChromeLayout.isWide(width: root.bounds.width, zoom: currentPage?.webView.pageZoom ?? 1)
    }

    private var docksPanel: Bool {
        ChromeLayout.docks(width: root.bounds.width, zoom: currentPage?.webView.pageZoom ?? 1)
    }

    var menuState: MenuState {
        MenuState(page: isFrontmost ? currentPage : nil, findText: hasFindText)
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
             #selector(MainWindowController.openSettings(_:)), #selector(MainWindowController.goToHistoryItem(_:)):
            instance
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
    init(page: InstancePage?, findText: Bool) {
        guard let page else { return }
        instance = true
        mode = page.mode
        failed = page.problem != nil
        canGoBack = page.webView.canGoBack
        canGoForward = page.webView.canGoForward
        sidebarShown = page.sidebarShown
        zoom = page.webView.pageZoom
        self.findText = findText
    }
}

@MainActor
final class RootView: NSView {
    var onLayout: () -> Void = {}
    var onAppearance: () -> Void = {}

    // The chrome's constraints change with the window's width; set during this pass, they still count for it.
    override func layout() {
        onLayout()
        super.layout()
    }

    override func viewDidChangeEffectiveAppearance() {
        super.viewDidChangeEffectiveAppearance()
        onAppearance()
    }
}

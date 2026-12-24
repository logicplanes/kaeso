import AppKit
import WebKit
import XCTest
@testable import Kaeso

// The window buttons are measured against a window of the same style that nothing else touches, so the tests follow each
// macOS's own metrics instead of numbers of their own.
@MainActor
final class WindowTitlebarTests: XCTestCase {
    private var harness: WindowHarness!
    private var others: [WindowHarness] = []
    private var references: [NSWindow] = []
    private let toolbarDelegate = ReferenceToolbar()

    override func tearDown() async throws {
        references.forEach { $0.orderOut(nil) }
        references = []
        await harness?.tearDown()
        harness = nil
        for other in others { await other.tearDown() }
        others = []
    }

    // A window with a unified toolbar, as Safari's and Finder's, and optionally one item as wide as Kaeso's buttons.
    private func reference(size: NSSize, item: Bool = false) -> NSWindow {
        let window = NSWindow(
            contentRect: NSRect(origin: .zero, size: size),
            styleMask: [.titled, .closable, .miniaturizable, .resizable, .fullSizeContentView],
            backing: .buffered,
            defer: false
        )
        window.isReleasedWhenClosed = false
        window.titleVisibility = .hidden
        window.titlebarAppearsTransparent = true
        window.toolbarStyle = .unified
        let toolbar = NSToolbar(identifier: "reference-\(UUID().uuidString)")
        toolbar.displayMode = .iconOnly
        if item { toolbar.delegate = toolbarDelegate }
        window.toolbar = toolbar
        window.layoutIfNeeded()
        references.append(window)
        return window
    }

    private func lights(of window: NSWindow) -> [NSRect] {
        [NSWindow.ButtonType.closeButton, .miniaturizeButton, .zoomButton].map { type in
            let button = window.standardWindowButton(type)!
            let frame = button.convert(button.bounds, to: nil)
            return NSRect(x: frame.minX, y: window.frame.height - frame.maxY, width: frame.width, height: frame.height)
        }
    }

    private func assertLightsAreAppKits(_ what: String, file: StaticString = #filePath, line: UInt = #line) {
        harness.window.layoutIfNeeded()
        let expected = lights(of: reference(size: harness.window.frame.size))
        XCTAssertEqual(lights(of: harness.window), expected, what, file: file, line: line)
    }

    // The toolbar item: a view as wide as all of Kaeso's buttons, which hold its start.
    private var controlsItem: NSView {
        harness.titlebarButton(#selector(MainWindowController.toggleSidebar(_:))).superview!.superview!
    }

    private var kaesosButtons: [TitlebarButton] {
        [
            #selector(MainWindowController.toggleSidebar(_:)), #selector(MainWindowController.showRecentPages(_:)),
            #selector(MainWindowController.goBack(_:)), #selector(MainWindowController.goForward(_:)),
        ]
            .map { harness.titlebarButton($0) }
            .filter { !$0.isHiddenOrHasHiddenAncestor }
    }

    // A button's place is its alignment rect: AppKit gives it a taller frame than the square it lays out.
    private func square(of button: TitlebarButton) -> NSRect {
        harness.fromTop(button.superview!, button.alignmentRect(forFrame: button.frame))
    }

    // Where a button's icon is drawn, the edges the sidebar's rows line up with.
    private func icon(of button: TitlebarButton) -> NSRect {
        let image = button.image!
        let scale = 8
        let bitmap = NSBitmapImageRep(
            bitmapDataPlanes: nil, pixelsWide: Int(image.size.width) * scale, pixelsHigh: Int(image.size.height) * scale, bitsPerSample: 8, samplesPerPixel: 4,
            hasAlpha: true, isPlanar: false, colorSpaceName: .deviceRGB, bytesPerRow: 0, bitsPerPixel: 0
        )!
        NSGraphicsContext.saveGraphicsState()
        NSGraphicsContext.current = NSGraphicsContext(bitmapImageRep: bitmap)
        image.draw(in: NSRect(x: 0, y: 0, width: bitmap.pixelsWide, height: bitmap.pixelsHigh))
        NSGraphicsContext.restoreGraphicsState()
        let drawn = (0 ..< bitmap.pixelsWide).filter { x in (0 ..< bitmap.pixelsHigh).contains { bitmap.colorAt(x: x, y: $0)!.alphaComponent > 0.5 } }
        let start = (Titlebar.buttonSize - image.size.width) / 2
        var rect = square(of: button)
        rect.origin.x += start + CGFloat(drawn.first!) / CGFloat(scale)
        rect.size.width = CGFloat(drawn.last! + 1 - drawn.first!) / CGFloat(scale)
        return rect
    }

    private var sidebar: TitlebarButton { harness.titlebarButton(#selector(MainWindowController.toggleSidebar(_:))) }
    private var history: TitlebarButton { harness.titlebarButton(#selector(MainWindowController.showRecentPages(_:))) }
    private var back: TitlebarButton { harness.titlebarButton(#selector(MainWindowController.goBack(_:))) }
    private var forward: TitlebarButton { harness.titlebarButton(#selector(MainWindowController.goForward(_:))) }

    // The sidebar's first row as the window shows it: its picture's left edge and its last symbol's right edge, in points.
    private func firstRow() -> (left: CGFloat, right: CGFloat) {
        let zoom = harness.controller.currentPage!.webView.pageZoom
        let left = Double(harness.string("String(document.querySelector('[data-picture]').getBoundingClientRect().left)")) ?? .nan
        let right = Double(harness.string("String(document.querySelector('[data-chevron]').getBoundingClientRect().right)")) ?? .nan
        return (CGFloat(left) * zoom, CGFloat(right) * zoom)
    }

    private func setSidebar(width: Int? = nil, collapsed: Bool? = nil) {
        if let width { harness.evaluate("document.querySelector('.sidebar-motion').style.width = '\(width)px'") }
        if let collapsed { harness.evaluate("document.querySelector('.sidebar-motion').toggleAttribute('data-collapsed', \(collapsed))") }
        let page = harness.controller.currentPage!
        harness.settle {
            harness.window.contentView?.layoutSubtreeIfNeeded()
            guard !harness.controller.placementQueued else { return false }
            return collapsed == true ? page.sidebarWidth == 0 : abs(icon(of: forward).maxX - firstRow().right) < 0.5
        }
        harness.window.contentView?.layoutSubtreeIfNeeded()
    }

    private func assertBackAndForwardEndWithTheFirstRow(_ what: String, file: StaticString = #filePath, line: UInt = #line) {
        XCTAssertEqual(icon(of: forward).maxX, firstRow().right, accuracy: 0.5, what, file: file, line: line)
        XCTAssertEqual(square(of: back).maxX + Titlebar.buttonGap, square(of: forward).minX, accuracy: 0.01, what, file: file, line: line)
        XCTAssertEqual(square(of: history).maxX + Titlebar.buttonGap, square(of: back).minX, accuracy: 0.01, what, file: file, line: line)
        XCTAssertEqual(square(of: back).midY, square(of: sidebar).midY, accuracy: 0.01, what, file: file, line: line)
    }

    private func assertBackAndForwardFollowTheSidebarButton(_ what: String, file: StaticString = #filePath, line: UInt = #line) {
        XCTAssertEqual(square(of: history).minX, square(of: sidebar).maxX + Titlebar.sidebarGap, accuracy: 0.01, what, file: file, line: line)
        XCTAssertEqual(square(of: back).minX, square(of: history).maxX + Titlebar.buttonGap, accuracy: 0.01, what, file: file, line: line)
        XCTAssertEqual(square(of: forward).minX, square(of: back).maxX + Titlebar.buttonGap, accuracy: 0.01, what, file: file, line: line)
    }

    private func assertButtonsOnTheLightsLine(_ what: String, file: StaticString = #filePath, line: UInt = #line) {
        harness.window.layoutIfNeeded()
        let close = lights(of: harness.window)[0]
        let zoom = lights(of: harness.window)[2]
        XCTAssertFalse(kaesosButtons.isEmpty, what, file: file, line: line)
        for button in kaesosButtons {
            let square = square(of: button)
            XCTAssertEqual(square.size, NSSize(width: Titlebar.buttonSize, height: Titlebar.buttonSize), what, file: file, line: line)
            XCTAssertEqual(square.midY, close.midY, accuracy: 0.01, "\(what): \(button.accessibilityLabel() ?? "")", file: file, line: line)
            XCTAssertGreaterThan(square.minX, zoom.maxX, what, file: file, line: line)
        }
    }

    private func showForeignPage(_ page: InstancePage) {
        page.webView.loadHTMLString("<p>Sign in with the identity provider</p>", baseURL: URL(string: "https://idp.example.org/authorize"))
        harness.settle { page.mode == .foreign && !page.webView.isLoading }
        harness.window.contentView?.layoutSubtreeIfNeeded()
    }

    func testTheWindowButtonsSitWhereAppKitPutsThemInAUnifiedToolbarWindowWhateverTheWindowShows() {
        for style in SidebarStyle.allCases {
            harness = WindowHarness(style: style)
            others.append(harness)
            let page = harness.show()
            assertLightsAreAppKits("\(style), console")

            for type in [NSWindow.didResignKeyNotification, NSWindow.didResignMainNotification, NSWindow.didBecomeMainNotification, NSWindow.didBecomeKeyNotification] {
                NotificationCenter.default.post(name: type, object: harness.window)
                harness.window.contentView?.superview?.needsLayout = true
                assertLightsAreAppKits("\(style), \(type.rawValue)")
            }

            harness.evaluate("document.documentElement.setAttribute('data-theme', 'dark')")
            harness.settle { harness.window.appearance?.name == .darkAqua }
            XCTAssertEqual(harness.window.appearance?.name, .darkAqua)
            assertLightsAreAppKits("\(style), dark")

            for size in [NSSize(width: 800, height: 600), NSSize(width: 1440, height: 900)] {
                harness.resize(to: size)
                assertLightsAreAppKits("\(style), \(Int(size.width)) wide")
            }

            page.zoom(by: 2)
            harness.window.contentView?.layoutSubtreeIfNeeded()
            assertLightsAreAppKits("\(style), page zoom")

            showForeignPage(page)
            assertLightsAreAppKits("\(style), another site's page")

            harness.window.orderOut(nil)
        }
        harness = nil
    }

    func testTheWindowButtonsStayAppKitsWhenTheWindowZooms() {
        harness = WindowHarness(style: .translucent, size: NSSize(width: 900, height: 640))
        harness.show()
        let before = harness.window.frame
        harness.window.zoom(nil)
        harness.settle { harness.window.frame != before && !harness.window.inLiveResize }
        assertLightsAreAppKits("zoomed")
        assertButtonsOnTheLightsLine("zoomed")
    }

    func testKaesosButtonsSitOnTheWindowButtonsCentreLine() {
        harness = WindowHarness(style: .glass)
        let page = harness.show()
        assertButtonsOnTheLightsLine("console")

        for type in [NSWindow.didResignKeyNotification, NSWindow.didResignMainNotification, NSWindow.didBecomeMainNotification, NSWindow.didBecomeKeyNotification] {
            NotificationCenter.default.post(name: type, object: harness.window)
            assertButtonsOnTheLightsLine(type.rawValue)
        }

        harness.resize(to: NSSize(width: 800, height: 600))
        assertButtonsOnTheLightsLine("narrow")

        page.zoom(by: 3)
        harness.window.contentView?.layoutSubtreeIfNeeded()
        assertButtonsOnTheLightsLine("page zoom")

        showForeignPage(page)
        XCTAssertEqual(kaesosButtons.count, 4)
        assertButtonsOnTheLightsLine("another site's page")
    }

    func testBackAndForwardEndWhereTheSidebarsFirstRowEndsWhateverItsWidth() {
        harness = WindowHarness(style: .translucent, size: NSSize(width: 1320, height: 820))
        let page = harness.show()
        setSidebar()
        assertBackAndForwardEndWithTheFirstRow("248 wide")
        assertButtonsOnTheLightsLine("248 wide")
        XCTAssertEqual(square(of: sidebar).minX, harness.fromTop(controlsItem).minX)

        for width in [232, 280] {
            setSidebar(width: width)
            assertBackAndForwardEndWithTheFirstRow("\(width) wide")
        }

        harness.evaluate("document.documentElement.setAttribute('data-shell-sidebar', 'glass')")
        setSidebar()
        assertBackAndForwardEndWithTheFirstRow("glass")

        page.zoom(by: 1)
        setSidebar()
        assertBackAndForwardEndWithTheFirstRow("page zoom")
        assertButtonsOnTheLightsLine("page zoom")

        setSidebar(collapsed: true)
        assertBackAndForwardFollowTheSidebarButton("sidebar hidden")
        XCTAssertEqual(harness.fromTop(controlsItem).width, Titlebar.controlsWidth)

        setSidebar(collapsed: false)
        assertBackAndForwardEndWithTheFirstRow("sidebar shown again")

        harness.resize(to: NSSize(width: 800, height: 600))
        harness.settle { page.sidebarWidth == 0 && !harness.controller.placementQueued }
        harness.window.contentView?.layoutSubtreeIfNeeded()
        assertBackAndForwardFollowTheSidebarButton("narrow")
        assertButtonsOnTheLightsLine("narrow")
    }

    // The window's side of the move, step by step; AppKit's toolbar would stand apart from the window there, a strip of its
    // own across the screen, so it hides with the menu bar and the buttons stand on the band. The window buttons slide back in
    // with the menu bar where they are in the window, so Kaeso's keep their places from the window, spacing included.
    func testInFullScreenTheButtonsStandOnTheBandWhereTheyStandInTheWindow() throws {
        harness = WindowHarness(style: .translucent, size: NSSize(width: 1320, height: 820))
        let page = harness.show()
        setSidebar()
        let band = harness.titlebar.height
        let titlebarVariable = "getComputedStyle(document.documentElement).getPropertyValue('--k-shell-titlebar')"
        let bar = harness.string(titlebarVariable)
        let pageTop = "String(document.querySelector('[data-sidebar-follows]').getBoundingClientRect().top)"
        let leadingVariable = "getComputedStyle(document.documentElement).getPropertyValue('--k-shell-leading')"
        let leading = harness.string(leadingVariable)
        let inWindow = kaesosButtons.map { square(of: $0).minX }
        let controller = harness.controller
        let window = harness.window
        controller.windowWillEnterFullScreen(Notification(name: NSWindow.willEnterFullScreenNotification, object: window))
        controller.windowDidEnterFullScreen(Notification(name: NSWindow.didEnterFullScreenNotification, object: window))
        window.contentView?.layoutSubtreeIfNeeded()

        XCTAssertEqual(window.toolbar?.isVisible, true)
        XCTAssertTrue(controller.window(window, willUseFullScreenPresentationOptions: [.fullScreen, .autoHideMenuBar, .autoHideDock]).contains(.autoHideToolbar))
        XCTAssertEqual(kaesosButtons.count, 4)
        for button in kaesosButtons {
            XCTAssertEqual(square(of: button).midY, band / 2, accuracy: 0.01, button.accessibilityLabel() ?? "")
        }
        for (button, x) in zip(kaesosButtons, inWindow) {
            XCTAssertEqual(square(of: button).minX, x, accuracy: 0.5, button.accessibilityLabel() ?? "")
        }
        XCTAssertGreaterThanOrEqual(square(of: sidebar).minX, lights(of: window).map(\.maxX).max() ?? 0)
        assertBackAndForwardEndWithTheFirstRow("full screen")
        XCTAssertEqual(harness.string(leadingVariable), leading)
        XCTAssertEqual(harness.string(titlebarVariable), bar)
        XCTAssertEqual(try XCTUnwrap(Double(harness.string(pageTop))), Double(band))

        let start = icon(of: sidebar).minX
        setSidebar(collapsed: true)
        XCTAssertEqual(icon(of: sidebar).minX, start)
        assertBackAndForwardFollowTheSidebarButton("full screen, sidebar hidden")
        setSidebar(collapsed: false)
        assertBackAndForwardEndWithTheFirstRow("full screen, sidebar shown again")

        controller.windowWillExitFullScreen(Notification(name: NSWindow.willExitFullScreenNotification, object: window))
        controller.windowDidExitFullScreen(Notification(name: NSWindow.didExitFullScreenNotification, object: window))
        XCTAssertEqual(window.toolbar?.isVisible, true)
        assertButtonsOnTheLightsLine("after full screen")
        assertLightsAreAppKits("after full screen")
        assertBackAndForwardEndWithTheFirstRow("after full screen")
        XCTAssertEqual(harness.string(titlebarVariable), bar)
        XCTAssertEqual(page.mode, .console)
    }

    // A screen narrower than the window shows the console's narrow layout in full screen. Back in the window, WebKit draws the
    // page late, so it can take its width back after the first measure and report nothing of its own; the window asks again.
    // The page here never draws, and the wait lets a report it queued before then run out.
    func testAfterAFullScreenNarrowerThanTheWindowBackAndForwardFindTheSidebarAgain() {
        harness = WindowHarness(style: .translucent, size: NSSize(width: 1320, height: 820))
        let page = harness.show()
        setSidebar()
        let controller = harness.controller
        let window = harness.window
        harness.evaluate("window.requestAnimationFrame = () => 0; window.setTimeout = () => 0;")
        harness.settle(seconds: 0.5) { false }
        controller.windowWillEnterFullScreen(Notification(name: NSWindow.willEnterFullScreenNotification, object: window))
        harness.evaluate("document.querySelector('.sidebar-motion').style.display = 'none'")
        controller.windowDidEnterFullScreen(Notification(name: NSWindow.didEnterFullScreenNotification, object: window))
        harness.settle { page.sidebarWidth == 0 }
        XCTAssertEqual(page.sidebarWidth, 0)

        controller.windowWillExitFullScreen(Notification(name: NSWindow.willExitFullScreenNotification, object: window))
        controller.windowDidExitFullScreen(Notification(name: NSWindow.didExitFullScreenNotification, object: window))
        harness.evaluate("document.querySelector('.sidebar-motion').style.display = ''")
        harness.settle(seconds: 3) {
            window.contentView?.layoutSubtreeIfNeeded()
            return abs(icon(of: forward).maxX - firstRow().right) < 0.5
        }
        window.contentView?.layoutSubtreeIfNeeded()
        assertBackAndForwardEndWithTheFirstRow("after full screen")
    }

    func testKaesosButtonsStartWhereAppKitPutsAToolbarsFirstItem() {
        harness = WindowHarness(style: .solid)
        harness.show()
        harness.window.layoutIfNeeded()
        let reference = reference(size: harness.window.frame.size, item: true)
        let item = reference.toolbar!.items[0].view!
        let frame = item.convert(item.bounds, to: nil)
        let theirs = NSRect(x: frame.minX, y: reference.frame.height - frame.maxY, width: frame.width, height: frame.height)
        let ours = harness.fromTop(controlsItem)
        XCTAssertEqual(ours.minX, theirs.minX)
        XCTAssertEqual(ours.midY, theirs.midY, accuracy: 0.01)
    }

    // Zoom scales the sidebar, so back and forward move with its first row; the bar itself, its buttons and the band keep
    // their size and line.
    func testThePageStartsBelowTheTitleBarAndPageZoomNeverScalesIt() throws {
        harness = WindowHarness(style: .translucent, size: NSSize(width: 1600, height: 900))
        let page = harness.show()
        harness.window.layoutIfNeeded()
        let lightsBefore = lights(of: harness.window)
        let sidebarBefore = square(of: sidebar)
        for level in [CGFloat(1), 1.25, 1.5] {
            while page.webView.pageZoom < level { page.zoom(by: 1) }
            harness.window.layoutIfNeeded()
            let wanted = (harness.titlebar.height / level).rounded()
            let script = "String(document.querySelector('[data-sidebar-follows]').getBoundingClientRect().top)"
            harness.settle { Double(harness.string(script)) == Double(wanted) }
            let top = try XCTUnwrap(Double(harness.string(script)))
            XCTAssertEqual(top, Double(wanted), "\(level)")
            XCTAssertEqual(CGFloat(top) * level, harness.titlebar.height, accuracy: level / 2, "\(level)")
            XCTAssertEqual(lights(of: harness.window), lightsBefore, "\(level)")
            XCTAssertEqual(square(of: sidebar), sidebarBefore, "\(level)")
            setSidebar()
            assertBackAndForwardEndWithTheFirstRow("\(level)")
            XCTAssertEqual(kaesosButtons.map { square(of: $0).size }, Array(repeating: sidebarBefore.size, count: 4), "\(level)")
        }
    }

    // The title bar never stands empty: a sign-in page, the first a window may show, and another site's page keep all of
    // Kaeso's buttons where the console has them, with the sidebar's off.
    func testKaesosButtonsStayOnTheTitleBarWhateverThePageShows() {
        harness = WindowHarness(style: .solid, size: NSSize(width: 800, height: 600))
        harness.html = { $0.name == "Northwind" ? FakeConsole.html(title: $0.name, console: false) : FakeConsole.html(title: $0.name) }
        let leading = "getComputedStyle(document.documentElement).getPropertyValue('--k-shell-leading')"
        harness.show(0, until: .publicPage)
        harness.window.layoutIfNeeded()
        XCTAssertEqual(kaesosButtons.count, 4)
        XCTAssertEqual([sidebar, history, back, forward].map(\.isEnabled), [false, false, false, false])
        let item = harness.fromTop(controlsItem)
        XCTAssertEqual(item.width, Titlebar.controlsWidth)
        XCTAssertGreaterThan(item.minX, lights(of: harness.window)[2].maxX)
        let wanted = "\(Int((item.minX + Titlebar.controlsWidth + Titlebar.pageGap).rounded()))px"
        XCTAssertEqual(harness.string(leading), wanted)

        let page = harness.show(1)
        XCTAssertEqual(kaesosButtons.count, 4)
        XCTAssertTrue(sidebar.isEnabled)
        XCTAssertEqual(harness.fromTop(controlsItem), item)
        XCTAssertEqual(harness.string(leading), wanted)
        XCTAssertEqual(harness.string("getComputedStyle(document.querySelector('[data-phone-bar] > div')).paddingLeft"), wanted)

        showForeignPage(page)
        XCTAssertEqual(kaesosButtons.count, 4)
        XCTAssertFalse(sidebar.isEnabled)
        XCTAssertEqual(square(of: sidebar).minX, item.minX)
        XCTAssertEqual(harness.fromTop(controlsItem), item)
    }

    func testANarrowWindowsBarLeavesAnOlderConsolesWordmarkOutAndKeepsItsActionsAtItsEndOnTheBandsCentreLine() {
        harness = WindowHarness(style: .solid, size: NSSize(width: 800, height: 600))
        harness.show()
        harness.window.layoutIfNeeded()
        let width = harness.window.contentView!.bounds.width
        XCTAssertFalse(ChromeLayout.isWide(width: width, zoom: 1))
        let display = { (selector: String) in self.harness.string("getComputedStyle(document.querySelector('[data-phone-bar] \(selector)')).display") }
        XCTAssertEqual(display("a"), "none")
        XCTAssertEqual(display("button[aria-haspopup]"), "none")
        XCTAssertNotEqual(display("[data-search]"), "none")

        let box = { (selector: String) -> (right: Double, middle: Double) in
            let edges = self.harness.string("(() => { const r = document.querySelector('\(selector)').getBoundingClientRect(); return [r.right, (r.top + r.bottom) / 2].join(' '); })()")
            let numbers = edges.split(separator: " ").compactMap { Double($0) }
            return numbers.count == 2 ? (numbers[0], numbers[1]) : (-1, -1)
        }
        let row = box("[data-phone-bar] > div")
        let search = box("[data-search]")
        XCTAssertEqual(row.right, Double(width))
        XCTAssertEqual(row.middle, Double(harness.titlebar.height / 2))
        XCTAssertEqual(search.right, row.right - 16)
        XCTAssertEqual(search.middle, row.middle, accuracy: 0.5)
    }

    func testTheSidebarsFirstRowLeavesAnOlderConsolesWordmarkOutOutsideEveryOrganization() {
        harness = WindowHarness(style: .solid)
        let welcome = """
        <div data-app-frame="screen"><div class="sidebar-motion"><nav data-sidebar-root><div><a href="/">KAESO</a><span><button>Search</button></span></div></nav></div><main data-sidebar-follows></main></div>
        """
        harness.html = { FakeConsole.html(title: $0.name).replacingOccurrences(of: #"<div data-app-frame="screen">[\s\S]*</main>\s*</div>"#, with: welcome, options: .regularExpression) }
        harness.show()
        XCTAssertEqual(harness.string("getComputedStyle(document.querySelector('[data-sidebar-root] > div > a')).display"), "none")
        XCTAssertNotEqual(harness.string("getComputedStyle(document.querySelector('[data-sidebar-root] button')).display"), "none")
    }

    func testTheToolbarShowsKaesosButtonsAsIconsOnly() throws {
        harness = WindowHarness(style: .solid)
        harness.show()
        let toolbar = try XCTUnwrap(harness.window.toolbar)
        XCTAssertEqual(harness.window.toolbarStyle, .unified)
        XCTAssertFalse(toolbar.allowsUserCustomization)
        XCTAssertEqual(toolbar.items.map(\.itemIdentifier), [.windowControls])
        XCTAssertFalse(toolbar.items[0].isBordered)
        toolbar.displayMode = .labelOnly
        XCTAssertEqual(toolbar.displayMode, .iconOnly)
        toolbar.displayMode = .iconAndLabel
        XCTAssertEqual(toolbar.displayMode, .iconOnly)
        assertLightsAreAppKits("after a display mode change")
    }
}

@MainActor
private final class ReferenceToolbar: NSObject, NSToolbarDelegate {
    private static let item = NSToolbarItem.Identifier("reference")

    func toolbarDefaultItemIdentifiers(_ toolbar: NSToolbar) -> [NSToolbarItem.Identifier] { [Self.item] }

    func toolbarAllowedItemIdentifiers(_ toolbar: NSToolbar) -> [NSToolbarItem.Identifier] { [Self.item] }

    func toolbar(_ toolbar: NSToolbar, itemForItemIdentifier itemIdentifier: NSToolbarItem.Identifier, willBeInsertedIntoToolbar flag: Bool) -> NSToolbarItem? {
        let view = NSView()
        view.translatesAutoresizingMaskIntoConstraints = false
        NSLayoutConstraint.activate([
            view.widthAnchor.constraint(equalToConstant: Titlebar.controlsWidth),
            view.heightAnchor.constraint(equalToConstant: Titlebar.buttonSize),
        ])
        let item = NSToolbarItem(itemIdentifier: itemIdentifier)
        item.view = view
        item.isBordered = false
        return item
    }
}

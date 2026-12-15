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
        [#selector(MainWindowController.toggleSidebar(_:)), #selector(MainWindowController.goBack(_:)), #selector(MainWindowController.goForward(_:))]
            .map { harness.titlebarButton($0) }
            .filter { !$0.isHiddenOrHasHiddenAncestor }
    }

    // A button's place is its alignment rect: AppKit gives it a taller frame than the square it lays out.
    private func square(of button: TitlebarButton) -> NSRect {
        harness.fromTop(button.superview!, button.alignmentRect(forFrame: button.frame))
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
        XCTAssertEqual(kaesosButtons.count, 2)
        assertButtonsOnTheLightsLine("another site's page")
    }

    // AppKit moves the window buttons into the menu bar's toolbar window in full screen; a hosted test can't take a space of
    // its own, so it follows the window's side of the move.
    func testKaesosButtonsAndThePageKeepTheTitleBarThroughFullScreen() {
        harness = WindowHarness(style: .translucent)
        let page = harness.show()
        let bar = harness.string("getComputedStyle(document.documentElement).getPropertyValue('--k-shell-titlebar')")
        let controller = harness.controller
        let window = harness.window
        controller.windowWillEnterFullScreen(Notification(name: NSWindow.willEnterFullScreenNotification, object: window))
        assertButtonsOnTheLightsLine("entering full screen")
        controller.windowDidEnterFullScreen(Notification(name: NSWindow.didEnterFullScreenNotification, object: window))
        assertButtonsOnTheLightsLine("in full screen")
        controller.windowWillExitFullScreen(Notification(name: NSWindow.willExitFullScreenNotification, object: window))
        controller.windowDidExitFullScreen(Notification(name: NSWindow.didExitFullScreenNotification, object: window))
        assertButtonsOnTheLightsLine("after full screen")
        assertLightsAreAppKits("after full screen")
        harness.settle { harness.string("getComputedStyle(document.documentElement).getPropertyValue('--k-shell-titlebar')") == bar }
        XCTAssertEqual(harness.string("getComputedStyle(document.documentElement).getPropertyValue('--k-shell-titlebar')"), bar)
        XCTAssertEqual(page.mode, .console)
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
        XCTAssertEqual(ours.width, Titlebar.controlsWidth)
        XCTAssertEqual(ours.midY, theirs.midY, accuracy: 0.01)
    }

    func testThePageStartsBelowTheTitleBarAndPageZoomNeverScalesIt() throws {
        harness = WindowHarness(style: .translucent, size: NSSize(width: 1600, height: 900))
        let page = harness.show()
        harness.window.layoutIfNeeded()
        let lightsBefore = lights(of: harness.window)
        let buttonsBefore = kaesosButtons.map(square(of:))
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
            XCTAssertEqual(kaesosButtons.map(square(of:)), buttonsBefore, "\(level)")
        }
    }

    // The page leaves the room of all of Kaeso's buttons whichever show: a sign-in page, the first a window may show, hides
    // them all, another site's page the sidebar's, and the console shows them.
    func testThePageLeavesTheRoomOfKaesosButtonsWhicheverShow() {
        harness = WindowHarness(style: .solid, size: NSSize(width: 800, height: 600))
        harness.html = { $0.name == "Northwind" ? FakeConsole.html(title: $0.name, console: false) : FakeConsole.html(title: $0.name) }
        let leading = "getComputedStyle(document.documentElement).getPropertyValue('--k-shell-leading')"
        harness.show(0, until: .publicPage)
        harness.window.layoutIfNeeded()
        XCTAssertTrue(kaesosButtons.isEmpty)
        let item = harness.fromTop(controlsItem)
        XCTAssertEqual(item.width, Titlebar.controlsWidth)
        XCTAssertGreaterThan(item.minX, lights(of: harness.window)[2].maxX)
        let wanted = "\(Int((item.minX + Titlebar.controlsWidth + Titlebar.pageGap).rounded()))px"
        XCTAssertEqual(harness.string(leading), wanted)

        let page = harness.show(1)
        XCTAssertEqual(kaesosButtons.count, 3)
        XCTAssertEqual(harness.fromTop(controlsItem), item)
        XCTAssertEqual(harness.string(leading), wanted)
        XCTAssertEqual(harness.string("getComputedStyle(document.querySelector('[data-phone-bar] > div')).paddingLeft"), wanted)

        showForeignPage(page)
        XCTAssertEqual(kaesosButtons.count, 2)
        XCTAssertEqual(square(of: kaesosButtons[0]).minX, item.minX)
        XCTAssertEqual(harness.fromTop(controlsItem), item)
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

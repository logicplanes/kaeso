import AppKit
import WebKit
import XCTest
@testable import Kaeso

@MainActor
final class WindowPointerTests: XCTestCase {
    private var harness: WindowHarness!
    private var others: [WindowHarness] = []

    override func tearDown() async throws {
        await harness?.tearDown()
        harness = nil
        for other in others { await other.tearDown() }
        others = []
    }

    private let sizes = [NSSize(width: 1440, height: 860), NSSize(width: 1100, height: 750), NSSize(width: 800, height: 600)]

    private func isWebView(_ view: NSView?, of page: InstancePage) -> Bool {
        guard let view else { return false }
        return view === page.webView || view.isDescendant(of: page.webView)
    }

    // The window's own buttons, and the column of the title bar that holds Kaeso's, in window coordinates: the only places
    // the page doesn't get the pointer. Around Kaeso's buttons the title bar moves the window, as a toolbar does. The column is
    // the toolbar's cell, which some macOS versions make 4 points wider than its view on each side.
    private func buttonFrames(in harness: WindowHarness) -> [NSRect] {
        let window = harness.window
        let lights = [NSWindow.ButtonType.closeButton, .miniaturizeButton, .zoomButton].compactMap { window.standardWindowButton($0) }
        var buttons: [NSView] = lights
        func collect(_ view: NSView) {
            for child in view.subviews {
                if let button = child as? TitlebarButton, !button.isHiddenOrHasHiddenAncestor { buttons.append(button) }
                collect(child)
            }
        }
        collect(window.contentView!.superview!)
        let height = harness.titlebar.height
        let item = harness.titlebarButton(#selector(MainWindowController.toggleSidebar(_:))).superview!.superview!
        let cell = item.superview ?? item
        let column = cell.convert(cell.bounds, to: nil)
        let bar = NSRect(x: column.minX, y: window.frame.height - height, width: column.width, height: height)
        return buttons.map { $0.convert($0.bounds, to: nil) } + [bar]
    }

    // The window places its controls a turn of the run loop after the page reports its frame, and the toolbar fits its cell to
    // them in the window's next layout.
    private func settle(_ harness: WindowHarness, _ page: InstancePage) {
        harness.settle { page.shellFrame.present && !harness.controller.placementQueued }
        harness.window.layoutIfNeeded()
    }

    // WebKit shows hover and takes clicks only where hit testing finds the web view; anything above it, even a gap between buttons, leaves hover stuck.
    func testThePageGetsThePointerEverywhereButOnTheButtonsInEveryMaterialAndSize() {
        for style in SidebarStyle.allCases {
            let harness = WindowHarness(style: style)
            others.append(harness)
            for wanted in sizes {
                harness.resize(to: wanted)
                let page = harness.show()
                settle(harness, page)
                // A small display, like a CI runner's, keeps the window smaller than asked: probe the window it got.
                let size = harness.window.frame.size
                let buttons = buttonFrames(in: harness)
                var misses: [String] = []
                // The outermost points and the rounded corners are the window's resize edge, which belongs to the window in every app.
                for x in stride(from: CGFloat(6), through: size.width - 6, by: 7) {
                    for y in stride(from: CGFloat(6), through: size.height - 6, by: 7) {
                        let point = NSPoint(x: x, y: y)
                        if buttons.contains(where: { $0.insetBy(dx: -1, dy: -1).contains(point) }) { continue }
                        let nearX = x < 20 || x > size.width - 20, nearY = y < 20 || y > size.height - 20
                        if nearX && nearY { continue }
                        let hit = harness.hit(point)
                        if !isWebView(hit, of: page) { misses.append("\(Int(x)),\(Int(y)) \(hit.map { String(describing: type(of: $0)) } ?? "nothing")") }
                    }
                }
                XCTAssertEqual(misses.count, 0, "\(style) at \(Int(wanted.width)) (\(Int(size.width))×\(Int(size.height))): \(misses.prefix(12).joined(separator: "; "))")
            }
            harness.window.orderOut(nil)
        }
    }

    // As in the two-tier layout of the system's apps: one title bar row, and below it the sidebar's first row and the page's
    // header on one line.
    func testThePagesCardStartsBelowTheTitleBarWithItsHeaderOnTheSidebarsFirstRowInEveryMaterial() {
        for style in SidebarStyle.allCases {
            let harness = WindowHarness(style: style)
            others.append(harness)
            harness.show()
            let size = harness.window.contentView!.bounds.size
            guard ChromeLayout.isWide(width: size.width, zoom: 1) else { continue }
            let bar = Int(harness.titlebar.height)
            let rect = "(() => { const r = document.querySelector('[data-sidebar-follows]').getBoundingClientRect(); return [r.left, r.top, innerWidth - r.right, innerHeight - r.bottom].join(' '); })()"
            XCTAssertEqual(harness.string(rect), "248 \(bar) 8 8", "\(style)")
            let middle = "(s) => { const r = document.querySelector(s).getBoundingClientRect(); return String((r.top + r.bottom) / 2); }"
            let header = Double(harness.string("(\(middle))('header')")) ?? 0
            let head = Double(harness.string("(\(middle))('[data-sidebar-root] > div:first-child')")) ?? 0
            XCTAssertEqual(header, head, "\(style)")
            XCTAssertEqual(header, Double(bar) + 26, "\(style)")

            harness.evaluate("document.querySelector('.sidebar-motion').setAttribute('data-collapsed', '')")
            XCTAssertEqual(harness.string(rect), "8 \(bar) 8 8", "\(style), collapsed")
            XCTAssertEqual(harness.string("getComputedStyle(document.querySelector('[data-sidebar-expand]')).display"), "none", "\(style), collapsed")
            harness.window.orderOut(nil)
        }
    }

    func testTheTitlebarButtonsTakeTheirOwnClicks() {
        harness = WindowHarness(style: .solid)
        harness.show()
        for action in [#selector(MainWindowController.toggleSidebar(_:)), #selector(MainWindowController.goBack(_:)), #selector(MainWindowController.goForward(_:))] {
            let button = harness.titlebarButton(action)
            XCTAssertFalse(button.isHiddenOrHasHiddenAncestor, "\(action)")
            XCTAssertTrue(harness.hit(harness.center(of: button)) === button, "\(action)")
        }
    }

    func testTheSidebarButtonFoldsAndUnfoldsTheConsolesSidebar() {
        harness = WindowHarness(style: .translucent)
        let page = harness.show()
        let button = harness.titlebarButton(#selector(MainWindowController.toggleSidebar(_:)))
        XCTAssertFalse(page.sidebarCollapsed)
        XCTAssertEqual(button.accessibilityLabel(), String(localized: "Hide Sidebar"))

        harness.click(at: harness.center(of: button))
        harness.settle { page.sidebarCollapsed }
        XCTAssertTrue(page.sidebarCollapsed)
        XCTAssertEqual(button.accessibilityLabel(), String(localized: "Show Sidebar"))

        harness.click(at: harness.center(of: button))
        harness.settle { !page.sidebarCollapsed }
        XCTAssertFalse(page.sidebarCollapsed)
    }

    // A page loaded from a string keeps no history in WebKit, so the test gives the buttons their state and their target.
    func testBackAndForwardAreOffWithoutHistoryAndSendTheirCommandsWhenOn() {
        harness = WindowHarness(style: .solid)
        let page = harness.show()
        let back = harness.titlebarButton(#selector(MainWindowController.goBack(_:)))
        let forward = harness.titlebarButton(#selector(MainWindowController.goForward(_:)))
        XCTAssertFalse(page.webView.canGoBack)
        XCTAssertFalse(back.isEnabled)
        XCTAssertFalse(forward.isEnabled)

        let recorder = ActionRecorder()
        back.target = recorder
        forward.target = recorder
        harness.click(at: harness.center(of: back))
        XCTAssertEqual(recorder.actions, [])

        back.isEnabled = true
        forward.isEnabled = true
        harness.click(at: harness.center(of: back))
        harness.click(at: harness.center(of: forward))
        XCTAssertEqual(recorder.actions, ["back", "forward"])
    }

    private func topCenter() -> NSPoint {
        NSPoint(x: harness.window.frame.width / 2, y: harness.window.frame.height - 14)
    }

    func testTheConsoleAndItsSignInPageGetTheTitleBarThemselves() {
        harness = WindowHarness(style: .solid)
        let page = harness.show()
        XCTAssertTrue(isWebView(harness.hit(topCenter()), of: page))

        harness.html = { FakeConsole.html(title: $0.name, console: false) }
        let signIn = harness.show(1, until: .publicPage)
        XCTAssertTrue(isWebView(harness.hit(topCenter()), of: signIn))
    }

    func testAProblemOrAnotherSitesPageGetsABandThatMovesTheWindow() {
        harness = WindowHarness(style: .solid)
        let page = harness.show()

        page.webView.loadHTMLString("<p>Sign in with the identity provider</p>", baseURL: URL(string: "https://idp.example.org/authorize"))
        harness.settle { page.mode == .foreign && !page.webView.isLoading }
        harness.window.contentView?.layoutSubtreeIfNeeded()
        XCTAssertEqual(page.mode, .foreign)
        XCTAssertTrue(harness.hit(topCenter()) is TitlebarDragView)
        XCTAssertTrue(isWebView(harness.hit(NSPoint(x: topCenter().x, y: harness.window.frame.height - harness.titlebar.height - 6)), of: page))
        XCTAssertEqual(page.webView.frame.maxY, page.bounds.height - harness.titlebar.height)

        page.recordFailure(URLError(.cannotFindHost), provisional: true)
        harness.window.contentView?.layoutSubtreeIfNeeded()
        XCTAssertNotNil(page.problem)
        XCTAssertTrue(harness.hit(topCenter()) is TitlebarDragView)
    }
}

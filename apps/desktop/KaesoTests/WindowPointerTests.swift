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

    // The window's own buttons and the title bar's, in window coordinates: the only places the page doesn't get the pointer.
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
        collect(window.contentView!)
        return buttons.map { $0.convert($0.bounds, to: nil) }
    }

    // WebKit shows hover and takes clicks only where hit testing finds the web view; anything above it, even a gap between buttons, leaves hover stuck.
    func testThePageGetsThePointerEverywhereButOnTheButtonsInEveryMaterialAndSize() {
        for style in SidebarStyle.allCases {
            let harness = WindowHarness(style: style)
            others.append(harness)
            for wanted in sizes {
                harness.resize(to: wanted)
                let page = harness.show()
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

    func testTheTitlebarButtonsSitOnTheHeaderOfThePagesCardInEveryMaterial() {
        for style in SidebarStyle.allCases {
            let harness = WindowHarness(style: style)
            others.append(harness)
            harness.show()
            let size = harness.window.contentView!.bounds.size
            guard ChromeLayout.isWide(width: size.width, zoom: 1) else { continue }
            let rect = "(() => { const r = document.querySelector('[data-sidebar-follows]').getBoundingClientRect(); return [r.left, r.top, innerWidth - r.right, innerHeight - r.bottom].join(' '); })()"
            XCTAssertEqual(harness.string(rect), "248 8 8 8", "\(style)")
            let header = Double(harness.string("(() => { const r = document.querySelector('header').getBoundingClientRect(); return String((r.top + r.bottom) / 2); })()"))
            let button = harness.titlebarButton(#selector(MainWindowController.toggleSidebar(_:)))
            XCTAssertEqual(size.height - harness.center(of: button).y, CGFloat(header ?? 0), accuracy: 1, "\(style)")

            harness.evaluate("document.querySelector('.sidebar-motion').setAttribute('data-collapsed', '')")
            XCTAssertEqual(harness.string(rect), "8 8 8 8", "\(style), collapsed")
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
        XCTAssertTrue(isWebView(harness.hit(NSPoint(x: topCenter().x, y: harness.window.frame.height - Titlebar.height - 6)), of: page))

        page.recordFailure(URLError(.cannotFindHost), provisional: true)
        harness.window.contentView?.layoutSubtreeIfNeeded()
        XCTAssertNotNil(page.problem)
        XCTAssertTrue(harness.hit(topCenter()) is TitlebarDragView)
    }
}

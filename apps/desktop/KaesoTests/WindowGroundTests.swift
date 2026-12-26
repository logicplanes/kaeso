import AppKit
import WebKit
import XCTest
@testable import Kaeso

// The window's ground beside a rail: what lies under the card, what moves the window, and who may say so.
@MainActor
final class WindowGroundTests: XCTestCase {
    private var harness: WindowHarness!
    private var others: [WindowHarness] = []

    override func tearDown() async throws {
        UserDefaults.standard.removeObject(forKey: Self.doubleClick)
        await harness?.tearDown()
        harness = nil
        for other in others { await other.tearDown() }
        others = []
    }

    private static let doubleClick = "AppleActionOnDoubleClick"

    private func settle(_ condition: () -> Bool) {
        harness.settle { condition() && !harness.controller.placementQueued }
        harness.window.contentView?.layoutSubtreeIfNeeded()
    }

    @discardableResult
    private func show(rail: Bool = true, style: SidebarStyle = .translucent, theme: String = "light", css: String = "", size: NSSize = NSSize(width: 1320, height: 860)) -> InstancePage {
        harness = WindowHarness(style: style, size: size)
        harness.html = { FakeConsole.html(title: $0.name, theme: theme, rail: rail).replacingOccurrences(of: "</style>", with: "\(css)</style>") }
        let page = harness.show()
        settle { page.shellFrame.present }
        return page
    }

    private func box(of selector: String) -> CGRect {
        let numbers = harness.string("(() => { const r = document.querySelector('\(selector)').getBoundingClientRect(); return [r.left, r.top, r.width, r.height].join(' '); })()")
            .split(separator: " ").compactMap { Double($0) }
        return numbers.count == 4 ? CGRect(x: numbers[0], y: numbers[1], width: numbers[2], height: numbers[3]) : .null
    }

    // A double-click on what moves the window zooms it, so the window itself tells where a press counts, through WebKit's own events.
    private func moves(_ x: CGFloat, _ y: CGFloat) -> Bool {
        let page = harness.controller.currentPage!
        let before = harness.window.frame
        let height = before.height
        let presses = { self.harness.string("String((window.seen || []).filter((e) => e.startsWith('mousedown')).length)") }
        let count = presses()
        let point = NSPoint(x: x, y: height - y)
        page.webView.mouseDown(with: harness.mouse(.leftMouseDown, at: point, clicks: 2))
        page.webView.mouseUp(with: harness.mouse(.leftMouseUp, at: point, clicks: 2))
        harness.settle { presses() != count }
        harness.settle(seconds: 0.3) { harness.window.frame != before }
        guard harness.window.frame != before else { return false }
        harness.resize(to: before.size)
        settle { harness.string("String(innerWidth)") == "\(Int(before.width))" }
        return true
    }

    func testTheRailAndTheRoomAroundTheCardMoveTheWindowAndTheCardBelowItsLineDoesNot() {
        UserDefaults.standard.set("Maximize", forKey: Self.doubleClick)
        show(size: NSSize(width: 1100, height: 600))
        let page = box(of: "[data-sidebar-follows]")
        let panel = box(of: "[data-sidebar-panel]")
        let project = box(of: "[data-area=project]")
        XCTAssertTrue(moves(20, 400), "the rail below its pictures")
        XCTAssertTrue(moves(3, project.midY), "the rail beside a picture")
        XCTAssertTrue(moves(page.midX, page.maxY + 4), "under the card")
        XCTAssertTrue(moves(page.maxX + 4, 300), "right of the card")
        XCTAssertTrue(moves(page.midX, harness.titlebar.center), "the title line")
        XCTAssertTrue(moves(230, harness.titlebar.center), "the title line over the panel")
        XCTAssertFalse(moves(project.midX, project.midY), "a picture in the rail is a button")
        XCTAssertFalse(moves(panel.midX, 400), "the panel")
        XCTAssertFalse(moves(page.midX, 400), "the page")
    }

    func testAPressOnAScrollBarNeverMovesTheWindow() {
        UserDefaults.standard.set("Maximize", forKey: Self.doubleClick)
        let css = """
        ::-webkit-scrollbar { width: 14px; background: silver; }
        [data-sidebar-rail] > div { height: 200px; }
        [data-sidebar-rail] > div::after { content: ""; flex: none; height: 900px; width: 1px; }
        """
        show(css: css, size: NSSize(width: 1100, height: 600))
        let part = box(of: "[data-sidebar-rail] > div")
        XCTAssertEqual(harness.string("String(document.querySelector('[data-sidebar-rail] > div').clientWidth)"), "\(Int(part.width) - 14)")
        XCTAssertFalse(moves(part.maxX - 5, part.midY), "the rail's scroll bar")
        XCTAssertTrue(moves(part.minX + 6, part.midY), "the rail beside it")
    }

    // Where a narrow window shows the page alone, as an earlier console's does, no ground is left to press.
    func testANarrowWindowOfAnEarlierConsoleMovesByItsLineAlone() {
        UserDefaults.standard.set("Maximize", forKey: Self.doubleClick)
        show(rail: false, css: "[data-sidebar-follows] { max-height: 300px; }", size: NSSize(width: 800, height: 600))
        XCTAssertEqual(harness.string("document.elementFromPoint(400, 500).getAttribute('data-app-frame')"), "screen")
        XCTAssertFalse(moves(400, 500))
    }

    // The panel over the page is no ground, and a window that couldn't be moved while it is open would feel stuck.
    func testBesideARailANarrowWindowMovesAsAWideOneAlsoWhileThePanelLiesOverThePage() {
        UserDefaults.standard.set("Maximize", forKey: Self.doubleClick)
        for width in [600, 700] as [CGFloat] {
            let page = show(size: NSSize(width: width, height: 600))
            others.append(harness)
            let project = box(of: "[data-area=project]")
            for over in [false, true] {
                if over { harness.controller.toggleSidebar(nil) }
                settle { page.shellFrame.over == over }
                XCTAssertTrue(moves(20, 400), "\(width), \(over): the rail below its pictures")
                XCTAssertTrue(moves(450, harness.titlebar.center), "\(width), \(over): the title line")
                XCTAssertTrue(moves(450, 596), "\(width), \(over): under the card")
                XCTAssertFalse(moves(project.midX, project.midY), "\(width), \(over): a picture in the rail is a button")
                XCTAssertFalse(moves(200, 400), "\(width), \(over): the page, or the panel over it")
            }
            harness.evaluate("document.body.insertAdjacentHTML('beforeend', '<div role=\"dialog\" aria-modal=\"true\">Create key</div>')")
            XCTAssertFalse(moves(450, harness.titlebar.center), "\(width): behind a dialog nothing moves the window")
            harness.window.orderOut(nil)
        }
        harness = nil
    }

    // Its own band moves the window there; the page below it, at whatever height, doesn't.
    func testAnotherSitesPageNeverMovesTheWindow() {
        UserDefaults.standard.set("Maximize", forKey: Self.doubleClick)
        let page = show(size: NSSize(width: 1100, height: 600))
        let html = """
        <html style="height: 100%"><body><script>
        window.seen = [];
        document.addEventListener("mousedown", () => { seen.push("mousedown"); webkit.messageHandlers.kaesoShell.postMessage({ type: "drag" }); });
        </script>Sign in with the identity provider</body></html>
        """
        page.webView.loadHTMLString(html, baseURL: URL(string: "https://idp.example.org/authorize"))
        settle { page.mode == .foreign && !page.webView.isLoading }
        XCTAssertFalse(moves(600, harness.titlebar.height + 20))
        XCTAssertFalse(moves(600, 400))
    }

    func testTheDesktopShowsThroughATranslucentWindowAndNotThroughASolidOneOrANarrowPageAlone() throws {
        for rail in [true, false] {
            for style in SidebarStyle.allCases {
                let page = show(rail: rail, style: style)
                others.append(harness)
                settle { page.sidebarWidth > 0 }
                let content = harness.window.contentView!, what = "\(style), rail: \(rail)"
                let veil = try XCTUnwrap(content.subviews.first { $0 is VeilView } as? VeilView)
                let material = try XCTUnwrap(content.subviews.first { $0 is NSVisualEffectView })
                XCTAssertEqual(material.isHidden, style == .solid, what)
                XCTAssertEqual(veil.amount, style == .solid ? 1 : 0, what)
                harness.appearance.transparency = 1
                settle { material.alphaValue < 1 }
                XCTAssertEqual(material.alphaValue, 0.7, accuracy: 0.001, what)
                XCTAssertEqual(veil.amount, style == .solid ? 1 : 0, what)

                harness.resize(to: NSSize(width: 800, height: 600))
                settle { page.shellFrame.collapsed || !rail && material.isHidden }
                XCTAssertEqual(material.isHidden, style == .solid || !rail, what)
                XCTAssertEqual(veil.amount, style == .solid || !rail ? 1 : 0, what)
                harness.window.orderOut(nil)
            }
        }
        harness = nil
    }

    // The console can be dark on a light Mac, and light on a dark one.
    func testTheGroundIsThatOfTheConsolesTheme() throws {
        for (theme, dark) in [("dark", true), ("light", false)] {
            let page = show(style: .solid, theme: theme)
            others.append(harness)
            settle { page.theme == theme && page.sidebarWidth > 0 }
            let veil = try XCTUnwrap(harness.window.contentView!.subviews.first { $0 is VeilView } as? VeilView)
            var ground: NSColor?
            veil.effectiveAppearance.performAsCurrentDrawingAppearance { ground = veil.color.usingColorSpace(.sRGB) }
            XCTAssertEqual(try XCTUnwrap(ground).brightnessComponent < 0.5, dark, theme)
            harness.window.orderOut(nil)
        }
        harness = nil
    }

    // Consoles of earlier versions still ask for Liquid Glass.
    func testAPageThatAsksForAStyleTheAppDoesNotHaveChangesNothing() {
        let page = show(style: .solid)
        harness.evaluate(#"kaesoShell.post({ type: "appearance", sidebar: "glass" })"#, in: page)
        harness.evaluate(#"kaesoShell.post({ type: "appearance", transparency: 0.2 })"#, in: page)
        settle { harness.appearance.transparency == 0.2 }
        XCTAssertEqual(harness.appearance.transparency, 0.2)
        XCTAssertEqual(harness.appearance.sidebar, .solid)
        XCTAssertEqual(harness.string("kaesoShell.appearance.sidebar"), "solid")
    }

    // The rail grows with the page, and the panel still begins where it ends.
    func testAtTheLargestPageZoomNoGroundShowsBetweenTheRailAndThePanel() {
        let page = show(size: NSSize(width: 2300, height: 900))
        for level in [1.75, 2] {
            while page.webView.pageZoom != level { page.zoom(by: 1) }
            settle { page.sidebarWidth > 400 && abs(box(of: "[data-sidebar-panel]").minY * level - harness.titlebar.height) < 1 }
            let rail = box(of: "[data-sidebar-rail]"), panel = box(of: "[data-sidebar-panel]")
            XCTAssertEqual(rail.width, Card.rail, accuracy: 0.1, "\(level)")
            XCTAssertEqual(rail.maxX, panel.minX, accuracy: 0.1, "\(level)")
            XCTAssertEqual(panel.maxX, box(of: "[data-sidebar-follows]").minX, accuracy: 0.1, "\(level)")
        }
        page.zoom(by: nil)
    }

    func testAutoLayoutKnowsWhereEveryButtonStands() {
        for rail in [true, false] {
            show(rail: rail)
            for action in [#selector(MainWindowController.toggleSidebar(_:)), #selector(MainWindowController.goBack(_:)), #selector(MainWindowController.goForward(_:))] {
                let button = harness.titlebarButton(action)
                XCTAssertFalse(button.hasAmbiguousLayout, "\(action)")
                let before = button.frame
                button.needsLayout = true
                harness.window.contentView!.needsLayout = true
                harness.window.layoutIfNeeded()
                XCTAssertEqual(button.frame, before, "\(action)")
            }
            harness.window.orderOut(nil)
        }
    }

    // A server's sign-in can end in its popup on a page of the instance, which runs the same script with the same handler.
    func testAWindowThePageOpenedNeverSpeaksForThisOneAndIsNeverDimmed() {
        let page = show()
        settle { page.sidebarWidth > 300 }
        let frame = page.shellFrame
        harness.controller.isInFront = { _ in false }
        NotificationCenter.default.post(name: NSWindow.didResignMainNotification, object: harness.window)
        settle { harness.string("String(document.documentElement.hasAttribute('data-shell-inactive'))") == "true" }

        let popup = PopupWindowController(configuration: page.webView.configuration, features: WKWindowFeatures(), parent: nil, instance: page.instance)
        defer { popup.close() }
        popup.window?.alphaValue = 0
        popup.window?.ignoresMouseEvents = true
        popup.window?.orderFront(nil)
        popup.webView.loadHTMLString(FakeConsole.html(title: "Signed in", theme: "dark", console: false), baseURL: page.instance.url)
        let read = { (expression: String) in self.harness.string(expression, in: popup.webView) }
        harness.settle { read("String(!!window.kaesoShell && document.title === 'Signed in')") == "true" && !popup.webView.isLoading }
        XCTAssertEqual(read("String(!!window.kaesoShell)"), "true", "the script runs in it")
        harness.settle { read("String(document.documentElement.hasAttribute('data-shell-inactive'))") == "false" }
        XCTAssertEqual(read("String(document.documentElement.hasAttribute('data-shell-inactive'))"), "false")

        let body = "(() => { const r = document.body.getBoundingClientRect(); return [r.left, r.top].join(' '); })()"
        harness.settle { read(body) == "0 0" }
        XCTAssertEqual(read(body), "0 0", "it has a title bar of its own and leaves no room for this window's buttons")

        popup.window?.setContentSize(NSSize(width: 1100, height: 600))
        popup.webView.loadHTMLString(FakeConsole.html(title: "Overview", rail: true), baseURL: page.instance.url)
        let title = "String(Math.round(document.querySelector('header h1')?.getBoundingClientRect().left))"
        harness.settle { read(title) == "\(Int(Card.rail) + 24)" }
        XCTAssertEqual(read(title), "\(Int(Card.rail) + 24)", "nor does its page's title")

        _ = read("kaesoShell.post({ type: 'frame', present: false, collapsed: false, rail: false, covered: false, width: 0, panel: '' }), ''")
        harness.settle(seconds: 0.5) { page.shellFrame != frame || page.theme == "dark" }
        XCTAssertEqual(page.shellFrame, frame)
        XCTAssertEqual(page.theme, "light")
    }
}

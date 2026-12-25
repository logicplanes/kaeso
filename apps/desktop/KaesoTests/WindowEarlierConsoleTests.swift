import AppKit
import WebKit
import XCTest
@testable import Kaeso

// This app with an instance of an earlier version, whose console has one sidebar and no rail: the page fills the window beside the
// sidebar, and no page of the instance leaves room for a rail.
@MainActor
final class WindowEarlierConsoleTests: XCTestCase {
    private var harness: WindowHarness!
    private var others: [WindowHarness] = []

    override func tearDown() async throws {
        await harness?.tearDown()
        harness = nil
        for other in others { await other.tearDown() }
        others = []
    }

    private func settle(_ condition: () -> Bool) {
        harness.settle { condition() && !harness.controller.placementQueued }
        harness.window.contentView?.layoutSubtreeIfNeeded()
    }

    private var sidebarButton: CGRect { harness.fromTop(harness.titlebarButton(#selector(MainWindowController.toggleSidebar(_:)))) }
    private var forward: CGRect { harness.fromTop(harness.titlebarButton(#selector(MainWindowController.goForward(_:)))) }
    private var material: NSView { harness.window.contentView!.subviews.first { $0 is NSVisualEffectView }! }

    private func root(_ expression: String) -> String { harness.string("String(document.documentElement.\(expression))") }

    private func load(_ html: String, _ page: InstancePage, at url: URL? = nil, until mode: InstancePage.Mode) {
        page.webView.loadHTMLString(html, baseURL: url ?? page.instance.url)
        settle { page.mode == mode && !page.webView.isLoading }
        XCTAssertEqual(page.mode, mode)
    }

    // The page alone, from edge to edge, and Kaeso's buttons after the window's own, as beside a hidden sidebar.
    private func assertThePageHasTheWholeWindow(_ page: InstancePage, _ what: String, line: UInt = #line) {
        XCTAssertEqual(harness.fromTop(page), NSRect(origin: .zero, size: harness.window.frame.size), what, line: line)
        XCTAssertEqual(page.superview?.layer?.cornerRadius, 0, what, line: line)
        XCTAssertTrue(material.isHidden, what, line: line)
        XCTAssertEqual(sidebarButton.minX, harness.titlebar.end + Titlebar.windowButtonsGap, what, line: line)
        XCTAssertEqual(forward.midY, harness.titlebar.center, what, line: line)
    }

    private func assertTheSignInHasNoCard(_ what: String, line: UInt = #line) {
        XCTAssertEqual(root("hasAttribute('data-shell-card')"), "false", what, line: line)
        XCTAssertEqual(harness.string("(() => { const r = document.body.getBoundingClientRect(); return [r.left, r.top, innerWidth - r.right].join(' '); })()"), "0 0 0", what, line: line)
        XCTAssertEqual(harness.string("getComputedStyle(document.body).borderRadius"), "0px", what, line: line)
    }

    func testTheSignInAnotherSiteAndAProblemHaveTheWholeWindowInEveryMaterial() {
        for style in SidebarStyle.allCases {
            harness = WindowHarness(style: style)
            others.append(harness)
            let page = harness.show()
            settle { page.sidebarWidth == 248 }

            load(FakeConsole.html(title: "Sign in", console: false), page, until: .publicPage)
            assertThePageHasTheWholeWindow(page, "signed out, \(style)")
            assertTheSignInHasNoCard("\(style)")

            load("<p>Sign in with the identity provider</p>", page, at: URL(string: "https://idp.example.org/authorize"), until: .foreign)
            assertThePageHasTheWholeWindow(page, "another site, \(style)")

            page.recordFailure(URLError(.cannotFindHost), provisional: true)
            settle { page.problem != nil }
            assertThePageHasTheWholeWindow(page, "a problem, \(style)")
            harness.window.orderOut(nil)
        }
        harness = nil
    }

    // What the app knows of the console outlives the pages without one, and the app itself.
    func testAfterARestartTheSignInHasTheWholeWindowFromItsFirstMoment() {
        let suite = DefaultsSuite()
        let first = WindowHarness(style: .translucent, suite: suite)
        others.append(first)
        harness = first
        let page = first.show()
        settle { page.sidebarWidth == 248 }
        load(FakeConsole.html(title: "Sign in", console: false), page, until: .publicPage)
        first.window.orderOut(nil)

        harness = WindowHarness(style: .translucent, names: [], suite: suite)
        harness.html = { FakeConsole.html(title: $0.name, console: false) }
        harness.controller.show(harness.store.instances[0].id)
        harness.window.contentView?.layoutSubtreeIfNeeded()
        XCTAssertEqual(sidebarButton.minX, harness.titlebar.end + Titlebar.windowButtonsGap, "before anything has loaded")
        XCTAssertTrue(material.isHidden, "before anything has loaded")
        let again = harness.show(0, until: .publicPage)
        settle { true }
        assertThePageHasTheWholeWindow(again, "after a restart")
        assertTheSignInHasNoCard("after a restart")
    }

    // An app from before this one remembers its console without a word about a rail, and that console had none.
    func testRightAfterTheAppsUpdateTheSignInHasTheWholeWindow() {
        let suite = DefaultsSuite()
        harness = WindowHarness(style: .translucent, suite: suite)
        let id = harness.store.instances[0].id
        suite.defaults.set(Data(#"{"console":true,"sidebarWidth":248,"collapsed":false,"panel":"rgb(255, 255, 255)","theme":"light"}"#.utf8), forKey: "page.\(id.uuidString)")
        harness.html = { FakeConsole.html(title: $0.name, console: false) }
        let page = harness.show(0, until: .publicPage)
        settle { true }
        assertThePageHasTheWholeWindow(page, "after the update")
        XCTAssertEqual(PageMemory(defaults: suite.defaults)[id]?.rail, .absent, "the sign-in page doesn't make it forget")
    }

    // Seen only with its sidebar hidden, the console has still shown that it has no rail.
    func testAConsoleOnlySeenWithItsSidebarHiddenHasNoRailEither() {
        harness = WindowHarness(style: .translucent)
        harness.html = { FakeConsole.html(title: $0.name).replacingOccurrences(of: "class=\"sidebar-motion\"", with: "class=\"sidebar-motion\" data-collapsed") }
        let page = harness.show()
        settle { page.sidebarCollapsed }
        load(FakeConsole.html(title: "Sign in", console: false), page, until: .publicPage)
        assertThePageHasTheWholeWindow(page, "signed out")
        assertTheSignInHasNoCard("signed out")
    }

    func testOnceTheInstanceIsUpdatedItsSignInIsTheConsolesCard() {
        harness = WindowHarness(style: .translucent)
        let page = harness.show()
        settle { page.sidebarWidth == 248 }
        load(FakeConsole.html(title: "Northwind", rail: true), page, until: .console)
        settle { page.sidebarWidth > 300 }
        load(FakeConsole.html(title: "Sign in", console: false), page, until: .publicPage)
        XCTAssertEqual(root("hasAttribute('data-shell-card')"), "true")
        XCTAssertEqual(sidebarButton.minX, harness.titlebar.axis * 2 + Titlebar.lineEdge)
        XCTAssertFalse(material.isHidden)
    }

    // A sidebar hidden in the console from before the rail leaves nothing beside the page, and the page's title follows the buttons.
    func testAHiddenSidebarLeavesNoRailInAnyMaterial() {
        for style in SidebarStyle.allCases {
            harness = WindowHarness(style: style)
            others.append(harness)
            let page = harness.show()
            settle { page.sidebarWidth == 248 }
            harness.controller.toggleSidebar(nil)
            settle { page.sidebarCollapsed && page.sidebarWidth == 0 }
            assertThePageHasTheWholeWindow(page, "\(style)")
            XCTAssertEqual(harness.string("String(document.querySelector('[data-sidebar-follows]').getBoundingClientRect().left)"), "0", "\(style)")
            XCTAssertEqual(harness.string("getComputedStyle(document.querySelector('[data-app-frame]'), '::after').content"), "none", "\(style)")
            harness.window.orderOut(nil)
        }
        harness = nil
    }

    @available(macOS 26.0, *)
    func testGlassStaysAPaneInsideTheWindowUnderTheWindowButtons() throws {
        harness = WindowHarness(style: .glass)
        let page = harness.show()
        settle { page.sidebarWidth == 248 }
        let glass = try XCTUnwrap(harness.window.contentView!.subviews.first { $0 is NSGlassEffectView } as? NSGlassEffectView)
        let height = harness.window.frame.height
        XCTAssertFalse(glass.isHidden)
        XCTAssertEqual(harness.fromTop(glass), NSRect(x: 8, y: 8, width: 232, height: height - 16))
        XCTAssertEqual(glass.cornerRadius, 18)

        load(FakeConsole.html(title: "Northwind", rail: true), page, until: .console)
        settle { page.sidebarWidth > 300 }
        XCTAssertEqual(harness.fromTop(glass), NSRect(origin: .zero, size: harness.window.frame.size), "beside a rail it is the window's ground")
        XCTAssertEqual(glass.cornerRadius, 0)
    }
}

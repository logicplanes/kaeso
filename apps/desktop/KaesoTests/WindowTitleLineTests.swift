import AppKit
import WebKit
import XCTest
@testable import Kaeso

// The page's part of the title bar: its header, or the name of a page without one, on the line of the window's buttons.
@MainActor
final class WindowTitleLineTests: XCTestCase {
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

    // Left, top, right and bottom in CSS pixels from the window's own edges.
    private func edges(of selector: String) -> String {
        harness.string("(() => { const r = document.querySelector('\(selector)').getBoundingClientRect(); return [r.left, r.top, innerWidth - r.right, innerHeight - r.bottom].join(' '); })()")
    }

    private func box(of selector: String) -> CGRect {
        let numbers = harness.string("(() => { const r = document.querySelector('\(selector)').getBoundingClientRect(); return [r.left, r.top, r.width, r.height].join(' '); })()")
            .split(separator: " ").compactMap { Double($0) }
        return numbers.count == 4 ? CGRect(x: numbers[0], y: numbers[1], width: numbers[2], height: numbers[3]) : .null
    }

    private func style(_ property: String, of selector: String, pseudo: String = "") -> String {
        harness.string("getComputedStyle(document.querySelector('\(selector)'), '\(pseudo)').getPropertyValue('\(property)')")
    }

    private var leading: CGFloat {
        CGFloat(Double(harness.string("String(parseFloat(document.documentElement.style.getPropertyValue('--k-shell-leading')))")) ?? .nan)
    }

    private static let settings = """
    <div class="settings-column"><header><h1>Members</h1></header><div style="height: 3000px">Everybody in the organization</div></div>
    """

    private func showSettings(size: NSSize = NSSize(width: 1320, height: 860)) {
        harness = WindowHarness(style: .solid, size: size)
        harness.html = { FakeConsole.html(title: $0.name, header: "", content: Self.settings) }
        harness.show()
    }

    private func scroll(to top: Int) {
        harness.evaluate("(() => { const b = document.querySelector('[data-frame-body]'); b.scrollTop = \(top); b.dispatchEvent(new Event('scroll')); })()")
    }

    func testThePageReachesTheWindowsEdgesWithItsHeaderOnTheWindowButtonsCentreLineInEveryMaterial() {
        for style in SidebarStyle.allCases {
            harness = WindowHarness(style: style)
            others.append(harness)
            harness.show()
            let band = harness.titlebar.height
            XCTAssertEqual(edges(of: "[data-sidebar-follows]"), "248 0 0 0", "\(style)")
            XCTAssertEqual(box(of: "[data-sidebar-follows] > header").minY, 0, "\(style)")
            XCTAssertEqual(box(of: "[data-sidebar-follows] > header").height, band, "\(style)")
            XCTAssertEqual(box(of: "h1").midY, harness.titlebar.center, accuracy: 0.5, "\(style)")
            XCTAssertEqual(box(of: "h1").minX, 248 + 24, "\(style)")
            XCTAssertEqual(self.style("border-radius", of: "[data-sidebar-follows]"), "0px", "\(style)")
            harness.window.orderOut(nil)
        }
        harness = nil
    }

    func testControlsInTheHeaderNeverMakeItTallerThanTheTitleBar() {
        harness = WindowHarness(style: .solid)
        harness.html = { FakeConsole.html(title: $0.name, header: "<header><h1>Overview</h1><div data-range role=\"radiogroup\" style=\"height: 32px\">7d 14d 30d</div><button>Share</button></header>") }
        harness.show()
        XCTAssertEqual(box(of: "[data-sidebar-follows] > header").height, harness.titlebar.height)
        XCTAssertEqual(box(of: "[data-range]").midY, harness.titlebar.center, accuracy: 0.5)
    }

    func testWithTheSidebarHiddenThePagesTitleStartsAfterTheWindowsButtonsAndNothingElseDoes() {
        harness = WindowHarness(style: .translucent)
        let page = harness.show()
        harness.controller.toggleSidebar(nil)
        harness.settle { page.sidebarCollapsed && page.sidebarWidth == 0 && !harness.controller.placementQueued }
        harness.window.contentView?.layoutSubtreeIfNeeded()
        XCTAssertEqual(edges(of: "[data-sidebar-follows]"), "0 0 0 0")
        XCTAssertEqual(style("display", of: "[data-sidebar-expand]"), "none")
        XCTAssertEqual(box(of: "h1").minX, leading)
        XCTAssertGreaterThan(leading, harness.fromTop(harness.titlebarButton(#selector(MainWindowController.goForward(_:)))).maxX)
        XCTAssertEqual(box(of: "[data-frame-body]").minX, 0)
    }

    // The command, its name and the title's place follow the sidebar of a console from before the rail, which collapses to
    // nothing, and of one with it, whose panel hides while the rail stays; the window's buttons are wider than the rail.
    func testTheSidebarCommandHidesAndShowsTheSidebarOfConsolesWithAndWithoutARail() {
        for (rail, shown, hidden) in [(false, CGFloat(248), CGFloat(0)), (true, 304, 52)] {
            harness = WindowHarness(style: .translucent)
            others.append(harness)
            harness.html = { FakeConsole.html(title: $0.name, rail: rail) }
            let page = harness.show()
            let command = NSMenuItem(title: "", action: #selector(MainWindowController.toggleSidebar(_:)), keyEquivalent: "")
            let button = harness.titlebarButton(#selector(MainWindowController.toggleSidebar(_:)))
            let back = { self.harness.fromTop(self.harness.titlebarButton(#selector(MainWindowController.goBack(_:)))) }
            let forward = { self.harness.fromTop(self.harness.titlebarButton(#selector(MainWindowController.goForward(_:)))) }
            let settled = { (width: CGFloat) in
                self.harness.settle { page.sidebarWidth == width && !self.harness.controller.placementQueued }
                self.harness.window.contentView?.layoutSubtreeIfNeeded()
                XCTAssertTrue(self.harness.controller.validateMenuItem(command))
            }
            for _ in 1...2 {
                settled(shown)
                XCTAssertEqual(command.title, "Hide Sidebar", "rail: \(rail)")
                XCTAssertEqual(button.accessibilityLabel(), "Hide Sidebar", "rail: \(rail)")
                XCTAssertEqual(box(of: "h1").minX, shown + 24, "rail: \(rail)")
                XCTAssertEqual(forward().midX, shown - Titlebar.rowEnd, accuracy: 0.5, "rail: \(rail)")

                harness.controller.toggleSidebar(nil)
                settled(hidden)
                XCTAssertEqual(command.title, "Show Sidebar", "rail: \(rail)")
                XCTAssertEqual(button.accessibilityLabel(), "Show Sidebar", "rail: \(rail)")
                XCTAssertEqual(edges(of: "[data-sidebar-follows]"), "\(Int(hidden)) 0 0 0", "rail: \(rail)")
                XCTAssertEqual(box(of: "h1").minX, leading, "rail: \(rail)")
                XCTAssertGreaterThan(leading, forward().maxX, "rail: \(rail)")
                XCTAssertEqual(back().minX, harness.fromTop(button).maxX + Titlebar.sidebarGap, accuracy: 0.5, "rail: \(rail)")
                harness.controller.toggleSidebar(nil)
            }
            harness.window.orderOut(nil)
        }
        harness = nil
    }

    // The window's button takes the place of the sidebar's own; in the rail the same mark is on the area the panel shows.
    func testTheRailKeepsTheAreaThatHidesThePanel() {
        harness = WindowHarness(style: .translucent)
        harness.show()
        XCTAssertEqual(style("display", of: "[data-sidebar-collapse]"), "none")

        harness.html = { FakeConsole.html(title: $0.name, rail: true) }
        harness.show(1)
        XCTAssertNotEqual(style("display", of: "[data-sidebar-collapse]"), "none")
        XCTAssertEqual(style("padding-right", of: "[data-sidebar-rail]"), "0px")
        XCTAssertEqual(box(of: "[data-sidebar-rail]").width, 52)
    }

    // Zoomed out, the sidebar is narrower than the window's buttons, which keep their size; above 150% the page's own buttons
    // are taller than the title bar, and the header grows with them.
    func testAtAPageZoomOf75To150PercentThePagesTitleStandsOnTheButtonsLineAndClearOfThem() {
        harness = WindowHarness(style: .solid, size: NSSize(width: 1700, height: 860))
        let page = harness.show()
        page.zoom(by: nil)
        for level in Zoom.levels where level <= 1.5 {
            while page.webView.pageZoom != level { page.zoom(by: level < page.webView.pageZoom ? -1 : 1) }
            harness.settle { abs(self.box(of: "[data-sidebar-follows] > header").height * level - self.harness.titlebar.height) < 1 && abs(page.sidebarWidth - 248 * level) < 1 }
            harness.window.contentView?.layoutSubtreeIfNeeded()
            let title = box(of: "h1")
            let forward = harness.fromTop(harness.titlebarButton(#selector(MainWindowController.goForward(_:))))
            XCTAssertEqual(title.midY * level, harness.titlebar.center, accuracy: 1, "\(level)")
            XCTAssertGreaterThan(title.minX * level, forward.maxX, "\(level)")
            XCTAssertGreaterThanOrEqual(title.minX, box(of: "[data-sidebar-follows]").minX + 23.5, "\(level)")
        }
        page.zoom(by: nil)
    }

    func testTextOnTheTitleLineIsNeverSelected() {
        harness = WindowHarness(style: .solid)
        harness.show()
        XCTAssertEqual(style("-webkit-user-select", of: "[data-sidebar-follows] > header"), "none")
        XCTAssertEqual(style("-webkit-user-select", of: "[data-frame-body] p"), "text")
    }

    func testAPageWithoutAHeaderStartsBelowTheTitleLineAndGetsItsHairlineOnlyWhileScrolled() {
        showSettings()
        XCTAssertEqual(box(of: "[data-frame-body]").minY, harness.titlebar.height)
        XCTAssertEqual(style("box-shadow", of: "[data-frame-body]"), "none")
        scroll(to: 1)
        XCTAssertNotEqual(style("box-shadow", of: "[data-frame-body]"), "none")
        scroll(to: 0)
        XCTAssertEqual(style("box-shadow", of: "[data-frame-body]"), "none")
    }

    func testAPageWithoutAHeaderNamesItselfOnTheTitleLineOnceItsOwnTitleHasScrolledAway() throws {
        showSettings()
        let page = "[data-sidebar-follows]"
        let shown = { self.harness.string("String(document.querySelector('\(page)').hasAttribute('data-shell-titled'))") }
        XCTAssertEqual(shown(), "false")
        XCTAssertEqual(style("opacity", of: page, pseudo: "::before"), "0")

        let title = box(of: "h1")
        scroll(to: Int(title.maxY - harness.titlebar.height) - 1)
        XCTAssertEqual(shown(), "false", "the page's own title still shows")

        scroll(to: Int((title.maxY - harness.titlebar.height).rounded(.up)))
        XCTAssertEqual(shown(), "true")
        XCTAssertTrue(style("content", of: page, pseudo: "::before").contains("Members"))
        XCTAssertEqual(style("height", of: page, pseudo: "::before"), "\(Int(harness.titlebar.height))px")
        XCTAssertEqual(style("padding-left", of: page, pseudo: "::before"), "24px")
        harness.settle { self.style("opacity", of: page, pseudo: "::before") == "1" }
        XCTAssertEqual(style("opacity", of: page, pseudo: "::before"), "1")

        scroll(to: 0)
        XCTAssertEqual(shown(), "false")
        scroll(to: 900)
        XCTAssertEqual(shown(), "true")
        harness.evaluate("document.querySelector('[data-frame-body]').outerHTML = '<header><h1>Overview</h1></header><div data-frame-body><p>Overview</p></div>'")
        harness.settle { shown() == "false" }
        XCTAssertEqual(shown(), "false", "the next page has a header of its own")
        XCTAssertEqual(style("content", of: page, pseudo: "::before"), "none", "the last name never fades out over the next title")
        XCTAssertEqual(style("padding-top", of: page), "0px")
    }

    func testTheNameOnTheTitleLineFollowsTheLanguage() {
        showSettings()
        scroll(to: 900)
        harness.settle(seconds: 0.4) { false }
        harness.evaluate("document.documentElement.lang = 'de'; document.querySelector('h1').firstChild.data = 'Mitglieder'")
        let name = { self.style("content", of: "[data-sidebar-follows]", pseudo: "::before") }
        harness.settle { name().contains("Mitglieder") }
        XCTAssertTrue(name().contains("Mitglieder"), name())
    }

    // The console slides the page after it has laid it out for the sidebar's new width, and only then the header would know
    // where the window's controls end; in the window the page stands where it belongs at once.
    func testThePageAndItsTitleNeverSlideWithTheSidebar() {
        harness = WindowHarness(style: .solid)
        harness.show()
        harness.evaluate("""
        (() => {
          const column = document.querySelector(".sidebar-motion");
          column.toggleAttribute("data-collapsed");
          column.setAttribute("data-sliding", "");
          document.querySelector("[data-sidebar-follows]").animate([{ transform: "translateX(248px)" }, { transform: "translateX(0)" }], 60000);
        })()
        """)
        XCTAssertEqual(box(of: "[data-sidebar-follows]").minX, 0)
        XCTAssertEqual(box(of: "h1").minX, leading)
        XCTAssertEqual(style("overflow-x", of: ".sidebar-motion"), "clip")
    }

    func testANarrowWindowKeepsItsBarWithoutThePagesName() {
        showSettings(size: NSSize(width: 800, height: 600))
        scroll(to: 900)
        XCTAssertEqual(style("content", of: "[data-sidebar-follows]", pseudo: "::before"), "none")
    }

    func testThePagesTitleAndActionsDimWithTheButtonsWhileAnotherWindowIsInFront() {
        harness = WindowHarness(style: .solid)
        harness.show()
        let dimmed = { self.harness.string("String(document.documentElement.hasAttribute('data-shell-inactive'))") }
        XCTAssertEqual(dimmed(), "false")
        XCTAssertEqual(style("opacity", of: "header"), "1")

        harness.controller.isInFront = { _ in false }
        NotificationCenter.default.post(name: NSWindow.didResignMainNotification, object: harness.window)
        harness.settle { dimmed() == "true" }
        XCTAssertEqual(style("opacity", of: "header"), "0.5")
        XCTAssertEqual(style("opacity", of: "[data-frame-body]"), "1")

        harness.resize(to: NSSize(width: 800, height: 600))
        harness.settle { self.style("display", of: "[data-phone-bar]") != "none" }
        XCTAssertEqual(style("opacity", of: "[data-phone-bar] > div"), "0.5")
        XCTAssertEqual(style("opacity", of: "[data-sidebar-follows] > header"), "1", "in a narrow window the header stands below the title bar")
        harness.resize(to: NSSize(width: 1320, height: 860))

        let page = harness.show(1)
        XCTAssertEqual(dimmed(), "true", "a page made behind another window starts dimmed")
        harness.controller.isInFront = { _ in true }
        NotificationCenter.default.post(name: NSWindow.didBecomeMainNotification, object: harness.window)
        harness.settle { dimmed() == "false" }
        XCTAssertEqual(dimmed(), "false")
        XCTAssertEqual(page.mode, .console)
    }

    // The window zooms from the page's header as from any title bar, and not from a control in it.
    func testADoubleClickOnTheHeaderZoomsTheWindow() {
        UserDefaults.standard.set("Maximize", forKey: Self.doubleClick)
        harness = WindowHarness(style: .solid, size: NSSize(width: 1100, height: 600))
        harness.html = { FakeConsole.html(title: $0.name, header: "<header><h1>Overview</h1><button style=\"margin-left: auto\">Share</button></header>") }
        harness.show()
        let before = harness.window.frame
        let height = before.height
        let button = box(of: "header button")
        let press = { (x: CGFloat, y: CGFloat) in
            let point = NSPoint(x: x, y: height - y)
            self.harness.window.sendEvent(self.harness.mouse(.leftMouseDown, at: point, clicks: 2))
            self.harness.window.sendEvent(self.harness.mouse(.leftMouseUp, at: point, clicks: 2))
        }
        let presses = { Double(self.harness.string("String(seen.filter((e) => e.startsWith('mousedown')).length)")) }

        press(button.midX, button.midY)
        harness.settle { presses() == 1 }
        harness.settle(seconds: 0.3) { self.harness.window.frame != before }
        XCTAssertEqual(harness.window.frame, before, "a press on a button is the button's")

        let title = box(of: "h1")
        press(title.midX, title.midY)
        harness.settle { self.harness.window.frame != before }
        XCTAssertNotEqual(harness.window.frame, before)
    }

    // A window without a sidebar, such as one that can't reach its instance, stands on the page's own ground.
    func testOnlyAConsolesSidebarLetsTheDesktopThrough() {
        harness = WindowHarness(style: .translucent)
        let material = harness.window.contentView!.subviews.first { $0 is NSVisualEffectView }!
        let page = harness.show()
        XCTAssertFalse(material.isHidden)
        page.recordFailure(URLError(.cannotFindHost), provisional: true)
        harness.window.contentView?.layoutSubtreeIfNeeded()
        XCTAssertTrue(material.isHidden)
    }
}

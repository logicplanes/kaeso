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
        harness.settle { page.shellFrame.collapsed && page.sidebarWidth == 0 && !harness.controller.placementQueued }
        harness.window.contentView?.layoutSubtreeIfNeeded()
        XCTAssertEqual(edges(of: "[data-sidebar-follows]"), "0 0 0 0")
        XCTAssertEqual(style("display", of: "[data-sidebar-expand]"), "none")
        XCTAssertEqual(box(of: "h1").minX, leading)
        XCTAssertGreaterThan(leading, harness.fromTop(harness.titlebarButton(#selector(MainWindowController.goForward(_:)))).maxX)
        XCTAssertEqual(box(of: "[data-frame-body]").minX, 0)
    }

    // The command and its name follow the sidebar of a console from before the rail, which collapses to nothing, and of one with
    // it, whose panel hides while the rail stays.
    func testTheSidebarCommandHidesAndShowsTheSidebarOfConsolesWithAndWithoutARail() {
        for rail in [false, true] {
            harness = WindowHarness(style: .translucent)
            others.append(harness)
            harness.html = { FakeConsole.html(title: $0.name, rail: rail) }
            let page = harness.show()
            let command = NSMenuItem(title: "", action: #selector(MainWindowController.toggleSidebar(_:)), keyEquivalent: "")
            for (name, collapsed) in [("Hide Sidebar", false), ("Show Sidebar", true), ("Hide Sidebar", false)] {
                settle { page.shellFrame.collapsed == collapsed }
                XCTAssertTrue(harness.controller.validateMenuItem(command))
                XCTAssertEqual(command.title, name, "rail: \(rail)")
                XCTAssertEqual(harness.titlebarButton(#selector(MainWindowController.toggleSidebar(_:))).accessibilityLabel(), name, "rail: \(rail)")
                harness.controller.toggleSidebar(nil)
            }
            harness.window.orderOut(nil)
        }
        harness = nil
    }

    // Kaeso's buttons, from the window's top left corner: the sidebar's, back and forward.
    private var buttons: [CGRect] {
        [#selector(MainWindowController.toggleSidebar(_:)), #selector(MainWindowController.goBack(_:)), #selector(MainWindowController.goForward(_:))]
            .map { harness.fromTop(harness.titlebarButton($0)) }
    }

    private func settle(_ condition: () -> Bool) {
        harness.settle { condition() && !harness.controller.placementQueued }
        harness.window.contentView?.layoutSubtreeIfNeeded()
    }

    private func showRail(style: SidebarStyle = .translucent, size: NSSize = NSSize(width: 1320, height: 860)) -> InstancePage {
        harness = WindowHarness(style: style, size: size)
        harness.html = { FakeConsole.html(title: $0.name, rail: true) }
        let page = harness.show()
        settle { page.sidebarWidth == harness.titlebar.axis * 2 + 248 }
        return page
    }

    func testBesideARailTheCardHasTheSameRoomOnEverySideAndTheRailStandsUnderTheWindowButtons() {
        for style in SidebarStyle.allCases {
            let page = showRail(style: style)
            others.append(harness)
            let rail = harness.titlebar.axis * 2
            XCTAssertEqual(page.sidebarWidth, rail + 248, "\(style)")
            XCTAssertEqual(box(of: "[data-sidebar-rail]").width, rail, "\(style)")
            XCTAssertEqual(box(of: "[data-place]").midX, harness.titlebar.axis, "\(style)")
            XCTAssertEqual(box(of: "[data-place]").midY, box(of: "[data-first-row]").midY, accuracy: 1, "\(style)")
            XCTAssertGreaterThanOrEqual(box(of: "[data-sidebar-rail] > div").minY, harness.titlebar.center + 7, "what scrolls ends below the window buttons")
            XCTAssertEqual(self.style("display", of: "[data-sidebar-collapse]"), "none", "the window's own button hides the panel")
            let panel = box(of: "[data-sidebar-panel]")
            XCTAssertEqual([panel.minX, panel.minY, panel.maxX], [rail, 8, rail + 248], "\(style)")
            XCTAssertEqual(edges(of: "[data-sidebar-follows]"), "\(Int(rail) + 248) 8 8 8", "\(style)")
            let corner = "\(Int(Card.radius))px"
            XCTAssertEqual(self.style("border-radius", of: "[data-sidebar-follows]"), "0px \(corner) \(corner) 0px", "\(style)")
            XCTAssertEqual(self.style("border-radius", of: "[data-sidebar-panel] > div"), "\(corner) 0px 0px \(corner)", "\(style)")
            harness.window.orderOut(nil)
        }
        harness = nil
    }

    // Shown, the panel's head ends with the sidebar button and back and forward lead the page; hidden, all three lead it.
    func testBesideARailTheWindowButtonsThePanelsNameAndThePagesTitleShareOneLine() {
        let page = showRail()
        let rail = harness.titlebar.axis * 2
        let line = harness.titlebar.center
        for _ in 1...2 {
            settle { !page.shellFrame.collapsed && page.sidebarWidth == rail + 248 }
            XCTAssertEqual(buttons.map(\.midY), [line, line, line])
            XCTAssertEqual(box(of: "[data-sidebar-head] b").midY, line, accuracy: 0.5)
            XCTAssertEqual(box(of: "h1").midY, line, accuracy: 0.5)
            XCTAssertEqual(buttons[0].maxX, rail + 248 - Titlebar.lineEdge)
            XCTAssertEqual(buttons[1].minX, rail + 248 + Titlebar.lineEdge)
            XCTAssertEqual(box(of: "h1").minX, buttons[2].maxX + Titlebar.pageGap)

            harness.controller.toggleSidebar(nil)
            settle { page.shellFrame.collapsed && page.sidebarWidth == rail }
            XCTAssertEqual(edges(of: "[data-sidebar-follows]"), "\(Int(rail)) 8 8 8")
            XCTAssertEqual(style("border-radius", of: "[data-sidebar-follows]"), "\(Int(Card.radius))px")
            XCTAssertEqual(buttons[0].minX, rail + Titlebar.lineEdge)
            XCTAssertEqual(buttons[1].minX, buttons[0].maxX + Titlebar.sidebarGap)
            XCTAssertEqual(buttons.map(\.midY), [line, line, line])
            XCTAssertEqual(box(of: "h1").minX, buttons[2].maxX + Titlebar.pageGap)
            harness.controller.toggleSidebar(nil)
        }
    }

    func testBesideARailTheLineAndTheAxisHoldAtEveryPageZoom() {
        let page = showRail(size: NSSize(width: 1700, height: 860))
        let windowButtonsEnd = harness.fromTop(harness.window.standardWindowButton(.closeButton)!).maxY
        let rail = harness.titlebar.axis * 2
        for level in Zoom.levels where level <= 1.5 {
            while page.webView.pageZoom != level { page.zoom(by: level < page.webView.pageZoom ? -1 : 1) }
            settle { abs(page.sidebarWidth - rail - 248 * level) < 2 && abs(box(of: "[data-sidebar-follows]").minY * level - Card.inset) < 0.5 }
            XCTAssertEqual(box(of: "[data-place]").midX * level, harness.titlebar.axis, accuracy: 1, "\(level)")
            XCTAssertEqual(box(of: "[data-place]").midY, box(of: "[data-first-row]").midY, accuracy: 1.5, "\(level)")
            XCTAssertGreaterThanOrEqual(box(of: "[data-sidebar-rail] > div").minY * level, windowButtonsEnd, "\(level): what scrolls ends below them")
            XCTAssertEqual(box(of: "h1").midY * level, harness.titlebar.center, accuracy: 1, "\(level)")
            XCTAssertEqual(box(of: "h1").minX * level, buttons[2].maxX + Titlebar.pageGap, accuracy: 2, "\(level)")
            XCTAssertLessThanOrEqual(box(of: "[data-sidebar-head] b").maxX * level, buttons[0].minX, "\(level): a long name ends before the sidebar button")
        }
        page.zoom(by: nil)
    }

    // Over the page the hidden panel is a sheet of its own, without the window's button on its first line.
    func testTheHiddenPanelComesOverThePageBelowTheLineWithItsOwnFirstLine() {
        let page = showRail()
        harness.controller.toggleSidebar(nil)
        settle { page.shellFrame.collapsed }
        harness.evaluate("document.querySelector('[data-sidebar-panel]').setAttribute('data-panel-over', '')")
        XCTAssertEqual(box(of: "[data-sidebar-panel] > div").minY, harness.titlebar.height)
        XCTAssertEqual(box(of: "[data-sidebar-head]").height, 52)
        XCTAssertEqual(style("padding-right", of: "[data-sidebar-head]"), "8px")
        XCTAssertEqual(style("margin-bottom", of: "[data-sidebar-head]"), "0px")
        XCTAssertEqual(style("border-bottom-left-radius", of: "[data-sidebar-panel] > div"), "\(Int(Card.radius))px", "its lower left corner is the card's")
    }

    // A narrow window is the wide one with its panel hidden, and the panel comes over the page and goes again by the same button.
    func testBesideARailANarrowWindowLooksAsAWideOneAndItsButtonBringsThePanelOverThePage() {
        let page = showRail(size: NSSize(width: 1320, height: 700))
        let rail = harness.titlebar.axis * 2
        let command = NSMenuItem(title: "", action: #selector(MainWindowController.toggleSidebar(_:)), keyEquivalent: "")
        for hides in [false, true] {
            if hides { harness.controller.toggleSidebar(nil) }
            for width in [900, 700, 600] as [CGFloat] {
                harness.resize(to: NSSize(width: width, height: 700))
                for (over, name) in [(false, "Show Sidebar"), (true, "Hide Sidebar")] {
                    settle { page.shellFrame.over == over && page.sidebarWidth == rail && harness.string("String(innerWidth)") == "\(Int(width))" }
                    XCTAssertEqual(edges(of: "[data-sidebar-follows]"), "\(Int(rail)) 8 8 8", "\(width)")
                    XCTAssertEqual(style("border-radius", of: "[data-sidebar-follows]"), "\(Int(Card.radius))px", "\(width)")
                    XCTAssertEqual(style("display", of: "[data-phone-bar]"), "none", "\(width)")
                    XCTAssertEqual(buttons[0].minX, rail + Titlebar.lineEdge, "\(width)")
                    XCTAssertEqual(buttons.map(\.midY), Array(repeating: harness.titlebar.center, count: 3), "\(width)")
                    XCTAssertEqual(box(of: "h1").midY, harness.titlebar.center, accuracy: 0.5, "\(width)")
                    XCTAssertEqual(box(of: "h1").minX, buttons[2].maxX + Titlebar.pageGap, "\(width)")
                    let panel = box(of: "[data-sidebar-panel] > div")
                    let height = harness.window.contentView!.bounds.height
                    XCTAssertEqual([panel.minX, panel.minY, height - panel.maxY], [rail, over ? harness.titlebar.height : 8, 8], "\(width)")
                    XCTAssertEqual(harness.string("String(document.elementFromPoint(200, 300).closest('[data-panel-over]') !== null)"), "\(over)", "\(width)")
                    XCTAssertTrue(harness.controller.validateMenuItem(command))
                    XCTAssertEqual(command.title, name, "\(width)")
                    XCTAssertEqual(harness.titlebarButton(#selector(MainWindowController.toggleSidebar(_:))).accessibilityLabel(), name, "\(width)")
                    harness.controller.toggleSidebar(nil)
                }
            }
            harness.controller.toggleSidebar(nil)
            settle { page.shellFrame.over }
            harness.resize(to: NSSize(width: 1320, height: 700))
            settle { !page.shellFrame.over && page.sidebarWidth == rail + (hides ? 0 : 248) }
            XCTAssertEqual(page.sidebarWidth, rail + (hides ? 0 : 248), "wide again the panel is as it was left")
            XCTAssertEqual(page.shellFrame.over, false)
        }
    }

    // Under a dialog the page dims, and what the window puts on its line with it; the panel over a narrow window's page isn't one.
    func testTheButtonsOnThePagesLineStepBackUnderADialog() {
        let page = showRail()
        let button = harness.titlebarButton(#selector(MainWindowController.goBack(_:)))
        XCTAssertEqual(button.alphaValue, 1)
        for (width, backdrop) in [(1320, "data-backdrop"), (1320, "class=\"fixed bg-overlay\""), (700, "data-backdrop"), (600, "data-backdrop")] as [(CGFloat, String)] {
            harness.resize(to: NSSize(width: width, height: 860))
            settle { page.shellFrame.collapsed == (width < 960) }
            if width < 960 {
                harness.controller.toggleSidebar(nil)
                settle { page.shellFrame.over }
                XCTAssertFalse(page.shellFrame.covered)
            }
            harness.evaluate("document.body.insertAdjacentHTML('beforeend', '<div id=\"dimmed\" \(backdrop)></div>')")
            settle { page.shellFrame.covered }
            harness.settle { button.alphaValue < 1 }
            XCTAssertEqual(button.alphaValue, 0.4, accuracy: 0.01, backdrop)
            harness.evaluate("document.getElementById('dimmed').remove()")
            settle { !page.shellFrame.covered }
            harness.settle { button.alphaValue == 1 }
            XCTAssertEqual(button.alphaValue, 1, backdrop)
        }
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

    // Over the page the panel's name is no part of the line.
    func testBehindAnotherWindowTheRailAndTheWholeLineBesideItDimAtEveryWidth() {
        let page = showRail()
        harness.controller.isInFront = { _ in false }
        NotificationCenter.default.post(name: NSWindow.didResignMainNotification, object: harness.window)
        harness.settle { self.style("opacity", of: "[data-sidebar-head]") == "0.5" }
        XCTAssertEqual(style("opacity", of: "[data-sidebar-head]"), "0.5")
        for width in [1320, 700, 600] as [CGFloat] {
            harness.resize(to: NSSize(width: width, height: 700))
            settle { page.shellFrame.collapsed == (width < 960) }
            for part in ["[data-sidebar-rail]", "[data-sidebar-follows] > header"] { XCTAssertEqual(style("opacity", of: part), "0.5", "\(width), \(part)") }
            for part in ["[data-first-row]", "[data-frame-body]"] { XCTAssertEqual(style("opacity", of: part), "1", "\(width), \(part)") }
        }
        harness.controller.toggleSidebar(nil)
        settle { page.shellFrame.over }
        XCTAssertEqual(style("opacity", of: "[data-sidebar-head]"), "1")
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

    // Before and without a console the window looks as it does with one: the same ground, the card in the same place, and Kaeso's
    // buttons leading its line.
    func testASignInPageAnotherSiteAndAProblemStandOnTheConsolesCard() {
        harness = WindowHarness(style: .translucent)
        // The first word about the network counts as a change, on which a page that failed loads again, over what the test loads.
        settle { !NetworkMonitor.shared.state.interfaces.isEmpty }
        let material = harness.window.contentView!.subviews.first { $0 is NSVisualEffectView }!
        harness.html = { FakeConsole.html(title: $0.name, console: false) }
        let page = harness.show(0, until: .publicPage)
        settle { true }
        let rail = harness.titlebar.axis * 2
        let assertPlaces = { (what: String) in
            XCTAssertFalse(material.isHidden, what)
            XCTAssertEqual(self.buttons[0].minX, rail + Titlebar.lineEdge, what)
            XCTAssertEqual(self.buttons.map(\.midY), Array(repeating: self.harness.titlebar.center, count: 3), what)
        }
        assertPlaces("signed out")
        XCTAssertEqual(edges(of: "body"), "\(Int(rail)) 8 8 8")
        XCTAssertEqual(style("border-radius", of: "body"), "\(Int(Card.radius))px")
        XCTAssertEqual(style("background-color", of: "html"), "rgba(0, 0, 0, 0)")

        let size = harness.window.frame.size
        let load = { (html: String, url: URL, done: () -> Bool) in
            page.webView.loadHTMLString(html, baseURL: url)
            self.settle { done() && page.problem == nil && !page.webView.isLoading }
        }
        load("<p>Sign in with the identity provider</p>", URL(string: "https://idp.example.org/authorize")!) { page.mode == .foreign }
        assertPlaces("another site")
        XCTAssertEqual(harness.fromTop(page), NSRect(x: rail, y: 8, width: size.width - rail - 8, height: size.height - 16))
        XCTAssertEqual(style("position", of: "body"), "static", "another site's page is left as it is")

        page.recordFailure(URLError(.cannotFindHost), provisional: true)
        settle { page.problem != nil }
        assertPlaces("a problem")
        XCTAssertEqual(harness.fromTop(page).minX, rail)
        XCTAssertEqual(page.superview?.layer?.cornerRadius, Card.radius)

        // Once the console has shown its rail, the smallest window looks so too.
        load(FakeConsole.html(title: "Northwind", rail: true), page.instance.url) { page.shellFrame.rail }
        harness.resize(to: NSSize(width: 600, height: 460))
        page.recordFailure(URLError(.cannotFindHost), provisional: true)
        settle { page.problem != nil }
        assertPlaces("a problem in the smallest window")
        XCTAssertEqual(harness.fromTop(page).minX, rail)
        load("<p>Sign in with the identity provider</p>", URL(string: "https://idp.example.org/authorize")!) { page.mode == .foreign }
        assertPlaces("another site in the smallest window")
        XCTAssertEqual(harness.fromTop(page), NSRect(x: rail, y: 8, width: 600 - rail - 8, height: 444))
        load(FakeConsole.html(title: "Sign in", console: false), page.instance.url) { page.mode == .publicPage }
        assertPlaces("signed out in the smallest window")
        XCTAssertEqual(edges(of: "body"), "\(Int(rail)) 8 8 8")
    }
}

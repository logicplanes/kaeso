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

    // A slide goes on while the test reads the page, however long that takes; held, it is where it is at that moment.
    private func holdSlides(at time: Int) {
        harness.evaluate("document.getAnimations().forEach((a) => { a.pause(); a.currentTime = \(time); })")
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
        settle { page.sidebarWidth == Card.rail + 248 }
        return page
    }

    // Left, top, right and bottom of the page: beside the panel or the rail, up to the window's top edge, whose line it carries.
    private func pagePlace(panel: CGFloat) -> String { "\(Int(Card.rail + panel)) 0 8 8" }

    // The card's own ground under the panel and the page.
    private func card(_ property: String) -> String { style(property, of: "[data-app-frame]", pseudo: "::before") }

    // The logo's centre is as far under the title bar's line as the red button's is from the window's top and left edges, and the
    // person's as far from the window's bottom.
    func testBesideARailTheCardLiesUnderTheLineAndTheRailStandsOnTheRedButtonsAxisInEveryMaterial() {
        for style in SidebarStyle.allCases {
            let page = showRail(style: style)
            others.append(harness)
            let red = harness.fromTop(harness.window.standardWindowButton(.closeButton)!)
            let band = harness.titlebar.height, height = harness.window.contentView!.bounds.height
            XCTAssertEqual(page.sidebarWidth, Card.rail + 248, "\(style)")
            XCTAssertEqual(box(of: "[data-sidebar-rail]").width, Card.rail, "\(style)")
            for part in ["[data-place]", "[data-area=project]", "[data-person]"] {
                XCTAssertEqual(box(of: part).midX, red.midX, accuracy: 0.5, "\(style), \(part)")
                XCTAssertEqual(box(of: part).size, CGSize(width: 40, height: 40), "\(style), \(part)")
            }
            XCTAssertEqual(box(of: "[data-place]").midY - band, red.midX, accuracy: 0.5, "\(style)")
            XCTAssertEqual(box(of: "[data-place]").midY, box(of: "[data-sidebar-head] b").midY, accuracy: 0.5, "\(style)")
            XCTAssertEqual(height - box(of: "[data-person]").midY, red.midX, accuracy: 0.5, "\(style)")
            XCTAssertEqual(box(of: "[data-sidebar-rail] > div").minY, band, "what scrolls ends below the window buttons")
            XCTAssertEqual(self.style("display", of: "[data-sidebar-collapse]"), "none", "the window's own button hides the panel")
            let panel = box(of: "[data-sidebar-panel]")
            XCTAssertEqual([panel.minX, panel.minY, panel.maxX, height - panel.maxY], [Card.rail, band, Card.rail + 248, 8], "\(style)")
            XCTAssertEqual(edges(of: "[data-sidebar-follows]"), pagePlace(panel: 248), "\(style)")
            XCTAssertEqual(box(of: "[data-frame-body]").minY, band, "\(style)")
            XCTAssertEqual(["left", "top", "right", "bottom"].map(card), ["\(Int(Card.rail))px", "\(Int(band))px", "8px", "8px"], "\(style)")
            XCTAssertEqual(card("border-radius"), "\(Int(Card.radius))px", "\(style)")
            XCTAssertEqual(card("background-color"), "rgb(255, 255, 255)", "\(style)")
            harness.window.orderOut(nil)
        }
        harness = nil
    }

    // The window's buttons, Kaeso's and the title are one group, at the same place on every page whatever the panel does.
    func testBesideARailNothingOnTheLineMovesWithThePanel() {
        let page = showRail()
        let line = harness.titlebar.center, gaps = Titlebar.Gaps.rail, size = Titlebar.buttonSize
        let start = harness.titlebar.end + SystemWindow.itemGap + gaps.sidebar
        let places = [start, start + size + gaps.back, start + 2 * size + gaps.back + gaps.forward]
        for _ in 1...2 {
            for hidden in [false, true] {
                settle { page.shellFrame.collapsed == hidden && page.sidebarWidth == Card.rail + (hidden ? 0 : 248) }
                XCTAssertEqual(edges(of: "[data-sidebar-follows]"), pagePlace(panel: hidden ? 0 : 248))
                XCTAssertEqual(buttons.map(\.midY), [line, line, line])
                XCTAssertEqual(buttons.map(\.minX), places)
                XCTAssertEqual(box(of: "h1").midY, line, accuracy: 0.5)
                XCTAssertEqual(box(of: "h1").minX, buttons[2].maxX + gaps.page)
                harness.controller.toggleSidebar(nil)
            }
        }
    }

    // The library's header tabs, whose row is as tall as the tabs and clips what lies outside it, as every box that scrolls does.
    private static let tabs = """
    <style>
    .tabs-room { flex: 1; min-width: 0; margin-left: 8px; }
    .tabs-room > div { display: flex; flex-direction: column; min-width: 0; }
    [role="tablist"] { display: flex; align-items: center; gap: 4px; min-width: 0; overflow: auto hidden; scroll-padding-inline: 16px; scrollbar-width: none; }
    [role="tab"] { flex: none; box-sizing: border-box; height: 32px; padding: 0 12px; border: 0; border-radius: 999px; }
    </style>
    <header><h1>Analytics</h1><div class="tabs-room"><div><div role="tablist"><button role="tab" aria-selected="true">Overview</button><button role="tab">Reliability</button>
    <button role="tab">Performance</button><button role="tab">Models and providers</button><button role="tab">Tools</button></div></div></div><div data-actions style="height: 28px">7d 14d 30d</div></header>
    """

    // Whether the chosen tab has outer shadows, and how much of them the boxes up to the header clip: left, top, right and bottom.
    private static let missing = """
    (() => {
      const tab = document.querySelector('[role="tab"][aria-selected="true"]'), at = tab.getBoundingClientRect(), missing = [0, 0, 0, 0];
      const shadows = getComputedStyle(tab).boxShadow.split(/,(?![^(]*\\))/).filter((s) => s !== "none" && !s.includes("inset"));
      for (const [x, y, blur, spread] of shadows.map((s) => s.replace(/[a-z-]+\\([^)]*\\)/g, "").trim().split(" ").map(parseFloat))) {
        const out = blur + spread, reach = [at.left - out + x, at.top - out + y, at.right + out + x, at.bottom + out + y];
        for (let box = tab.parentElement; !box.matches("[data-sidebar-follows]"); box = box.parentElement) {
          if (getComputedStyle(box).overflowX === "visible") continue;
          const r = box.getBoundingClientRect();
          [r.left - reach[0], r.top - reach[1], reach[2] - r.right, reach[3] - r.bottom].forEach((out, side) => (missing[side] = Math.max(missing[side], out)));
        }
      }
      return [shadows.length > 0, ...missing.map((out) => Math.round(out * 100) / 100)].join(" ");
    })()
    """

    func testNothingClipsTheEdgeAndTheShadowOfTheChosenTabAndTheirRoomMovesNothing() {
        for style in SidebarStyle.allCases {
            for width in [1320.0, 700] {
                harness = WindowHarness(style: style, size: NSSize(width: width, height: 800))
                others.append(harness)
                harness.html = { FakeConsole.html(title: $0.name, rail: true, header: Self.tabs) }
                let page = harness.show(), what = "\(style), \(width) wide"
                settle { page.shellFrame.rail && page.shellFrame.collapsed == (width < 960) }
                let choose = { (tab: String, scrolled: String) in
                    self.harness.evaluate("for (const tab of document.querySelectorAll('[role=tab]')) tab.setAttribute('aria-selected', tab.matches(':\(tab)-child'))")
                    self.harness.evaluate("document.querySelector('[role=tablist]').scrollLeft = \(scrolled)")
                }
                let room = box(of: ".tabs-room"), line = harness.titlebar.center

                choose("first", "0")
                XCTAssertEqual(harness.string(Self.missing), "true 0 0 0 0", "the first tab, \(what)")
                XCTAssertEqual(box(of: "[role=tab]").minX, room.minX, "the first tab, \(what)")
                XCTAssertEqual(room.minX, box(of: "h1").maxX + 8, accuracy: 0.01, what)

                choose("last", "9999")
                XCTAssertEqual(harness.string(Self.missing), "true 0 0 0 0", "the last tab, \(what)")
                XCTAssertEqual(harness.string("String(document.querySelector('[role=tablist]').scrollLeft > 0)"), String(width < 960), what)
                if width < 960 { XCTAssertEqual(box(of: "[role=tab]:last-child").maxX, room.maxX, accuracy: 0.5, "the last tab, \(what)") }

                XCTAssertEqual(room.height, 28, what)
                XCTAssertEqual(room.maxX, box(of: "[data-actions]").minX, accuracy: 0.01, what)
                for part in [".tabs-room", "[role=tab]", "h1", "[data-actions]"] { XCTAssertEqual(box(of: part).midY, line, accuracy: 0.5, "\(part), \(what)") }
                harness.window.orderOut(nil)
            }
        }
        harness = nil
    }

    // WebKit draws no line thinner than one of the screen's pixels.
    func testTheEdgeOfTheChosenTabIsAWholePixelOnEveryScreen() {
        harness = WindowHarness(style: .solid)
        harness.html = { FakeConsole.html(title: $0.name, rail: true, header: Self.tabs) }
        let page = harness.show()
        for scale in [1, 2] {
            page.webView.setValue(scale, forKey: "overrideDeviceScaleFactor")
            settle { harness.string("String(devicePixelRatio)") == "\(scale)" }
            XCTAssertEqual(harness.string("String(devicePixelRatio)"), "\(scale)")
            XCTAssertEqual(style("box-shadow", of: "[role=tab][aria-selected=true]").components(separatedBy: ", rgb").first, "rgba(0, 0, 0, 0.08) 0px 0px 0px \(scale == 1 ? "1px" : "0.5px")", "\(scale)x")
        }
    }

    // The library lays the page out for its new width and slides all of it. Here the card and the line stand still, and the content
    // starts where it stood, for as long and on the curve the panel takes.
    func testBesideARailThePagesContentSlidesWithThePanelWhileTheLineAndTheCardStandStill() {
        let page = showRail()
        harness.evaluate("document.documentElement.style.cssText += '; --k-duration-overlay: 60s; --k-ease-drawer: linear'")
        harness.evaluate("document.querySelector('header').insertAdjacentHTML('beforeend', '<div class=\"page-head-actions\" style=\"margin-left: auto\"><button id=\"share\">Share</button></div>')")
        let text = { self.box(of: "[data-frame-body] p").minX }, panel = { self.box(of: "[data-sidebar-panel] > div").minX }
        let line = { [self.box(of: "h1"), self.box(of: "#share")] }
        let shown = text(), still = line()
        let sliding = { self.harness.string("String(document.querySelector('.sidebar-motion').hasAttribute('data-sliding'))") == "true" }
        let press = { (pointer: Bool) in self.harness.evaluate(ShellScript.toggleSidebarEvent(byPointer: pointer)) }
        press(true)
        settle { sliding() }
        XCTAssertTrue(sliding())
        let starts = "JSON.stringify([...new Set(document.getAnimations().map((a) => a.startTime))])"
        settle { !harness.string(starts).contains("null") }
        XCTAssertFalse(harness.string(starts).contains(","), "in the panel's own frame: \(harness.string(starts))")
        holdSlides(at: 0)
        XCTAssertEqual(box(of: "[data-sidebar-follows]").minX, Card.rail)
        XCTAssertEqual(line(), still)
        XCTAssertEqual(text(), shown, accuracy: 1)

        // Pressed again on its way, both turn back where they are.
        holdSlides(at: 24000)
        let turn = (text(), panel())
        XCTAssertEqual(turn.0, shown - 0.4 * 248, accuracy: 1)
        XCTAssertEqual(turn.0 - shown, turn.1 - Card.rail, accuracy: 1, "the page's text goes with the panel")
        press(true)
        settle { harness.string("String(document.querySelector('[data-panel-hidden]') === null)") == "true" }
        holdSlides(at: 0)
        XCTAssertEqual(text(), turn.0, accuracy: 1)
        XCTAssertEqual(panel(), turn.1, accuracy: 1)
        press(true)

        let arrive = "document.getAnimations().forEach((a) => a.finish())"
        harness.evaluate(arrive)
        settle { page.shellFrame.collapsed && !sliding() }
        XCTAssertEqual(text(), shown - 248)
        XCTAssertEqual(line(), still)
        press(true)
        settle { sliding() }
        holdSlides(at: 0)
        XCTAssertEqual(text(), shown - 248, accuracy: 1)
        XCTAssertEqual(line(), still)
        harness.evaluate(arrive)

        settle { !page.shellFrame.collapsed && !sliding() }
        press(false)
        settle { page.shellFrame.collapsed }
        XCTAssertFalse(sliding(), "from the keyboard it is there at once")
    }

    // Its text is a column in the middle of the page, so it goes half the panel's way.
    func testBesideARailASettingsPagesColumnGoesHalfThePanelsWayAndItsNameStandsStill() {
        harness = WindowHarness(style: .solid, size: NSSize(width: 1100, height: 700))
        harness.html = {
            FakeConsole.html(title: $0.name, rail: true, header: "", content: """
            <style>:root { --k-duration-overlay: 60s; --k-ease-drawer: linear; } .settings-column { box-sizing: border-box; max-width: 720px; margin: 0 auto; padding: 0 24px; }</style>
            <div class="settings-column"><header><h1>Members</h1></header><div><section>Everybody</section></div></div>
            """)
        }
        let page = harness.show()
        let text = { self.box(of: ".settings-column section").minX }, name = { self.box(of: "h1") }
        let sliding = { self.harness.string("String(document.querySelector('.sidebar-motion').hasAttribute('data-sliding'))") == "true" }
        settle { page.sidebarWidth == Card.rail + 248 && name().minX == leading }
        let shown = text(), still = name()
        XCTAssertEqual([still.minX, still.midY], [leading, harness.titlebar.center])
        for start in [shown, shown - 124] {
            harness.evaluate(ShellScript.toggleSidebarEvent(byPointer: true))
            settle { sliding() }
            XCTAssertTrue(sliding())
            holdSlides(at: 0)
            XCTAssertEqual(text(), start, accuracy: 1)
            XCTAssertEqual(name(), still)
            for edge in ["left + 2", "right - 2"] {
                XCTAssertEqual(harness.string("(() => { const s = document.querySelector('.settings-column section'), r = s.getBoundingClientRect(); return String(document.elementFromPoint(r.\(edge), r.top + 2) === s); })()"), "true", "nothing of it is cut off at its \(edge)")
            }
            harness.evaluate("document.getAnimations().forEach((a) => a.finish())")
            settle { !sliding() }
            XCTAssertEqual(text(), start == shown ? shown - 124 : shown)
            XCTAssertEqual(name(), still)
        }
    }

    // A notice over the whole page comes before its header, and stands under the line as the card's first part.
    func testANoticeOverThePageStandsInTheCardUnderItsHeader() {
        let page = showRail()
        harness.evaluate("document.querySelector('[data-sidebar-follows]').insertAdjacentHTML('afterbegin', '<div id=\"notice\" style=\"height: 40px; flex: none\">Viewing as Ada</div>')")
        harness.controller.toggleSidebar(nil)
        settle { page.shellFrame.collapsed }
        XCTAssertEqual(box(of: "h1").midY, harness.titlebar.center, accuracy: 0.5)
        XCTAssertEqual(box(of: "#notice").minY, harness.titlebar.height)
        XCTAssertEqual(box(of: "[data-frame-body]").minY, harness.titlebar.height + 40)
        for side in ["top-left", "top-right"] {
            XCTAssertEqual(style("border-\(side)-radius", of: "#notice"), "\(Int(Card.radius))px", side)
            XCTAssertEqual(style("border-\(side)-radius", of: "[data-frame-body]"), "0px", side)
        }
    }

    func testBesideARailTheLineAndTheAxisHoldAtEveryPageZoom() {
        let page = showRail(size: NSSize(width: 1700, height: 860))
        let red = harness.fromTop(harness.window.standardWindowButton(.closeButton)!)
        let places = buttons
        for level in Zoom.levels where level <= 1.5 {
            while page.webView.pageZoom != level { page.zoom(by: level < page.webView.pageZoom ? -1 : 1) }
            let rail = Card.rail * max(1, level)
            settle { abs(page.sidebarWidth - rail - 248 * level) < 2 && abs(box(of: "[data-frame-body]").minY * level - harness.titlebar.height) < 1 }
            XCTAssertEqual(box(of: "[data-place]").midX * level, red.midX * max(1, level), accuracy: 1, "\(level)")
            XCTAssertEqual(box(of: "[data-place]").midY, box(of: "[data-sidebar-head] b").midY, accuracy: 1, "\(level)")
            XCTAssertGreaterThanOrEqual(box(of: "[data-sidebar-rail] > div").minY * level, red.maxY, "\(level): what scrolls ends below them")
            XCTAssertEqual(box(of: "h1").midY * level, harness.titlebar.center, accuracy: 1, "\(level)")
            XCTAssertEqual(box(of: "h1").minX * level, buttons[2].maxX + Titlebar.Gaps.rail.page, accuracy: 2, "\(level)")
            XCTAssertEqual(buttons, places, "\(level)")
        }
        page.zoom(by: nil)
    }

    // Over the page the hidden panel has the card's edges and corners, so nothing of it stands outside.
    func testThePanelOverThePageEndsWhereTheCardDoes() {
        let page = showRail()
        harness.controller.toggleSidebar(nil)
        settle { page.shellFrame.collapsed }
        harness.evaluate("document.querySelector('[data-sidebar-panel]').setAttribute('data-panel-over', '')")
        let panel = box(of: "[data-sidebar-panel] > div"), corner = "\(Int(Card.radius))px"
        XCTAssertEqual([panel.minX, panel.minY, harness.window.contentView!.bounds.height - panel.maxY], [Card.rail, harness.titlebar.height, 8])
        for side in ["top-left", "bottom-left"] { XCTAssertEqual(style("border-\(side)-radius", of: "[data-sidebar-panel] > div"), corner, side) }
        XCTAssertEqual(style("clip-path", of: "[data-sidebar-panel]"), "inset(0px -1320px 0px 0px round \(corner) 0px 0px \(corner))")
        XCTAssertEqual(box(of: "[data-sidebar-head]").height, 52)
    }

    // A narrow window is the wide one with its panel hidden, and the panel comes over the page and goes again by the same button.
    func testBesideARailANarrowWindowLooksAsAWideOneAndItsButtonBringsThePanelOverThePage() {
        let page = showRail(size: NSSize(width: 1320, height: 700))
        let rail = Card.rail
        let places = buttons
        let command = NSMenuItem(title: "", action: #selector(MainWindowController.toggleSidebar(_:)), keyEquivalent: "")
        for hides in [false, true] {
            if hides { harness.controller.toggleSidebar(nil) }
            for width in [900, 700, 600] as [CGFloat] {
                harness.resize(to: NSSize(width: width, height: 700))
                for (over, name) in [(false, "Show Sidebar"), (true, "Hide Sidebar")] {
                    settle { page.shellFrame.over == over && page.sidebarWidth == rail && harness.string("String(innerWidth)") == "\(Int(width))" }
                    XCTAssertEqual(edges(of: "[data-sidebar-follows]"), pagePlace(panel: 0), "\(width)")
                    XCTAssertEqual(style("display", of: "[data-phone-bar]"), "none", "\(width)")
                    XCTAssertEqual(buttons, places, "\(width)")
                    XCTAssertEqual(box(of: "h1").midY, harness.titlebar.center, accuracy: 0.5, "\(width)")
                    XCTAssertEqual(box(of: "h1").minX, buttons[2].maxX + Titlebar.Gaps.rail.page, "\(width)")
                    let panel = box(of: "[data-sidebar-panel] > div")
                    let height = harness.window.contentView!.bounds.height
                    XCTAssertEqual([panel.minX, panel.minY, height - panel.maxY], [rail, harness.titlebar.height, 8], "\(width)")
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

    // Beside a rail a settings page's title is the one on the line, and the card begins with its content.
    func testBesideARailASettingsPagesTitleStandsOnTheLineAndStaysThereWhileItScrolls() {
        harness = WindowHarness(style: .translucent)
        harness.html = {
            FakeConsole.html(title: $0.name, rail: true, header: "", content: """
            <style>.settings-column > header { display: flex; flex-wrap: wrap; } .settings-column > div { margin-top: 24px; padding-top: 16px; height: 3000px; } [data-first] { margin-top: 32px; } .pt-16 { padding-top: 16px; }</style>
            <div class="settings-column"><header><h1>Members</h1></header><div><div data-first>Everybody in the organization</div></div></div>
            """)
        }
        let page = harness.show()
        settle { page.sidebarWidth == Card.rail + 248 && box(of: "h1").minX == leading }
        let title = box(of: "h1"), band = harness.titlebar.height
        XCTAssertEqual([title.minX, title.midY], [leading, harness.titlebar.center])
        XCTAssertEqual(style("font-size", of: "h1"), "15px")
        XCTAssertEqual(harness.string("String(document.querySelector('[data-shell-titled]'))"), "null", "named once")
        XCTAssertEqual(box(of: "[data-frame-body]").minY, band)
        for (first, what) in [
            ("<div data-first>Members</div>", "tabs"), ("<section><div data-first>No links</div></section>", "a list in a section"),
            ("<div class=\"pt-16\"><b data-first style=\"display: block; margin: 0\">Active</b></div>", "a toolbar"),
        ] {
            harness.evaluate("document.querySelector('.settings-column > div').innerHTML = '\(first)'")
            XCTAssertEqual(box(of: "[data-first]").minY, band + 16, what)
        }
        scroll(to: 40)
        XCTAssertEqual(box(of: "[data-first]").minY, band + 16 - 40)
        XCTAssertEqual(box(of: "h1"), title)
        XCTAssertEqual(style("box-shadow", of: "[data-frame-body]"), "none", "the card's edge parts them")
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
    // where the window's controls end; beside a sidebar without a rail the page stands where it belongs at once.
    func testThePageAndItsTitleNeverSlideWithASidebarWithoutARail() {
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

    func testBehindAnotherWindowTheRailAndTheLineDimAtEveryWidthAndTheCardDoesNot() {
        let page = showRail()
        harness.controller.isInFront = { _ in false }
        NotificationCenter.default.post(name: NSWindow.didResignMainNotification, object: harness.window)
        harness.settle { self.style("opacity", of: "[data-sidebar-rail]") == "0.5" }
        for width in [1320, 700, 600] as [CGFloat] {
            harness.resize(to: NSSize(width: width, height: 700))
            settle { page.shellFrame.collapsed == (width < 960) }
            for part in ["[data-sidebar-rail]", "[data-sidebar-follows] > header"] { XCTAssertEqual(style("opacity", of: part), "0.5", "\(width), \(part)") }
            for part in ["[data-sidebar-head]", "[data-first-row]", "[data-frame-body]"] { XCTAssertEqual(style("opacity", of: part), "1", "\(width), \(part)") }
        }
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
    // buttons where they always are.
    // Without a rail the sidebar's edges are already the system's.
    func testMoreContrastStrengthensTheEdgesAroundARailsCardAlone() {
        let strengthened = """
        String([...document.adoptedStyleSheets].flatMap((sheet) => [...sheet.cssRules])
          .filter((rule) => rule.conditionText?.includes('prefers-contrast'))
          .flatMap((rule) => [...rule.cssRules]).some((rule) => document.documentElement.matches(rule.selectorText)))
        """
        harness = WindowHarness()
        harness.html = { FakeConsole.html(title: $0.name, rail: $0.name == "Northwind") }
        let page = harness.show()
        settle { page.shellFrame.rail }
        XCTAssertEqual(harness.string(strengthened), "true")
        page.webView.loadHTMLString(FakeConsole.html(title: "Earlier"), baseURL: page.instance.url)
        settle { page.shellFrame.present && !page.shellFrame.rail }
        XCTAssertEqual(harness.string(strengthened), "false")
    }

    func testASignInPageAnotherSiteAndAProblemHaveTheRailsRoomTooAndTheButtonsStayWhereTheyAre() {
        harness = WindowHarness(style: .translucent)
        // The first word about the network counts as a change, on which a page that failed loads again, over what the test loads.
        settle { !NetworkMonitor.shared.state.interfaces.isEmpty }
        let material = harness.window.contentView!.subviews.first { $0 is NSVisualEffectView }!
        harness.html = { FakeConsole.html(title: $0.name, console: false) }
        let page = harness.show(0, until: .publicPage)
        settle { true }
        let left = Card.inset, band = harness.titlebar.height
        let assertPlaces = { (what: String) in
            XCTAssertFalse(material.isHidden, what)
            XCTAssertEqual(self.buttons[0].minX, self.harness.titlebar.end + SystemWindow.itemGap + Titlebar.Gaps.rail.sidebar, what)
            XCTAssertEqual(self.buttons.map(\.midY), Array(repeating: self.harness.titlebar.center, count: 3), what)
        }
        assertPlaces("signed out")
        XCTAssertEqual(edges(of: "body"), "\(Int(left)) \(Int(band)) 8 8")
        XCTAssertEqual(style("border-radius", of: "body"), "\(Int(Card.radius))px")
        XCTAssertEqual(style("background-color", of: "html"), "rgba(0, 0, 0, 0)")
        harness.evaluate("document.body.insertAdjacentHTML('beforeend', '<style>.h-dvh { height: 100dvh } .min-h-dvh { min-height: 100dvh }</style><i class=\"h-dvh\" style=\"display: block\"></i><i class=\"min-h-dvh\" style=\"display: block\"></i>')")
        for page in [".h-dvh", ".min-h-dvh"] {
            XCTAssertEqual(box(of: page).height, box(of: "body").height, "\(page), as tall as the window in a browser, fills the card")
        }

        let size = harness.window.frame.size
        let load = { (html: String, url: URL, done: () -> Bool) in
            page.webView.loadHTMLString(html, baseURL: url)
            self.settle { done() && page.problem == nil && !page.webView.isLoading }
            self.harness.rest()
        }
        load("<p>Sign in with the identity provider</p>", URL(string: "https://idp.example.org/authorize")!) { page.mode == .foreign }
        assertPlaces("another site")
        XCTAssertEqual(harness.fromTop(page), NSRect(x: left, y: band, width: size.width - left - 8, height: size.height - band - 8))
        XCTAssertEqual(style("position", of: "body"), "static", "another site's page is left as it is")

        page.recordFailure(URLError(.cannotFindHost), provisional: true)
        settle { page.problem != nil }
        assertPlaces("a problem")
        XCTAssertEqual(harness.fromTop(page).minX, left)
        XCTAssertEqual(page.superview?.layer?.cornerRadius, Card.radius)

        // Once the console has shown its rail, the smallest window looks so too.
        load(FakeConsole.html(title: "Northwind", rail: true), page.instance.url) { page.shellFrame.rail }
        harness.resize(to: NSSize(width: 600, height: 460))
        page.recordFailure(URLError(.cannotFindHost), provisional: true)
        settle { page.problem != nil }
        assertPlaces("a problem in the smallest window")
        XCTAssertEqual(harness.fromTop(page).minX, left)
        load("<p>Sign in with the identity provider</p>", URL(string: "https://idp.example.org/authorize")!) { page.mode == .foreign }
        assertPlaces("another site in the smallest window")
        XCTAssertEqual(harness.fromTop(page), NSRect(x: left, y: band, width: 600 - left - 8, height: 460 - band - 8))
        load(FakeConsole.html(title: "Sign in", console: false), page.instance.url) { page.mode == .publicPage }
        assertPlaces("signed out in the smallest window")
        XCTAssertEqual(edges(of: "body"), "\(Int(left)) \(Int(band)) 8 8")
    }
}

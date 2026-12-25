import AppKit
import XCTest
@testable import Kaeso

// What the console opens over the page, as @logicplanes/kaeso-ui lays it out, kept clear of the window buttons by shell.css.
@MainActor
final class WindowOverlayTests: XCTestCase {
    private var harness: WindowHarness!

    override func tearDown() async throws {
        await harness?.tearDown()
        harness = nil
    }

    private static let overlays = """
        <style>
        .sheet-motion { position: fixed; }
        [data-nav-sheet] { top: 0; bottom: 0; left: 0; width: 248px; }
        .sheet-motion[data-side="right"] { top: 8px; right: 8px; bottom: 8px; width: 640px; max-width: calc(100vw - 16px); }
        .viewport { position: fixed; inset: 0; display: flex; align-items: center; justify-content: center; padding: 16px; }
        .dialog-limits { width: 560px; max-height: calc(100dvh - 48px); overflow: hidden; }
        h2 { margin: 0; }
        </style>
        <div class="sheet-motion" data-side="left" data-nav-sheet><nav data-sidebar-root><button id="switcher">Northwind Labs</button></nav></div>
        <div class="sheet-motion" data-side="right" id="sheet"><h2>GPT-6 Luna</h2></div>
        <div class="viewport"><div class="dialog-limits" id="dialog"><h2>Create key</h2><div style="height: 3000px"></div></div></div>
        """

    private func open(size: NSSize, rail: Bool = false) {
        harness = WindowHarness(style: .solid, size: size)
        harness.html = { FakeConsole.html(title: $0.name, rail: rail, content: Self.overlays) }
        harness.show()
    }

    private func top(_ id: String) -> CGFloat {
        CGFloat((harness.evaluate("document.getElementById('\(id)').getBoundingClientRect().top") as? NSNumber)?.doubleValue ?? -1)
    }

    // The lowest edge of the window's own buttons, as they are drawn, in the page's pixels.
    private var buttonsBottom: CGFloat {
        let content = harness.window.contentView!
        let frames = [#selector(MainWindowController.toggleSidebar(_:)), #selector(MainWindowController.goBack(_:)), #selector(MainWindowController.goForward(_:))]
            .map { harness.titlebarButton($0) }
            .map { $0.superview!.convert($0.alignmentRect(forFrame: $0.frame), to: content) }
        return content.isFlipped ? frames.map(\.maxY).max()! : content.bounds.height - frames.map(\.minY).min()!
    }

    func testANarrowWindowsSidebarSheetStartsBelowTheWindowButtons() {
        open(size: NSSize(width: 800, height: 700))
        XCTAssertGreaterThanOrEqual(top("switcher"), buttonsBottom)
    }

    func testANarrowWindowOpensSheetsUnderItsBar() {
        open(size: NSSize(width: 800, height: 700))
        XCTAssertEqual(top("sheet"), harness.titlebar.height)
        XCTAssertGreaterThanOrEqual(top("sheet"), buttonsBottom)
    }

    func testAWideWindowKeepsSheetsBesideTheWindowButtons() {
        open(size: NSSize(width: 1320, height: 860))
        XCTAssertEqual(top("sheet"), 8)
    }

    func testBesideARailTheLoadingBarRunsBetweenThePagesRoundCorners() throws {
        open(size: NSSize(width: 1240, height: 700), rail: true)
        let bar = try XCTUnwrap(harness.window.contentView!.subviews.lazy.compactMap { $0 as? LoadProgressBar }.first)
        let width = harness.window.contentView!.bounds.width
        XCTAssertEqual(bar.frame.minX, Card.rail + 248, "square beside the panel")
        XCTAssertEqual(bar.frame.maxX, width - Card.inset - Card.radius)
        harness.controller.toggleSidebar(nil)
        harness.settle { bar.frame.minX == Card.rail + Card.radius }
        XCTAssertEqual(bar.frame.minX, Card.rail + Card.radius)
        XCTAssertEqual(bar.frame.maxX, width - Card.inset - Card.radius)
    }

    func testTheShapeOfAPageOnItsWayStandsUnderTheLineToo() {
        harness = WindowHarness(style: .solid, size: NSSize(width: 700, height: 700))
        let boot = "<div id='boot'><style>#boot { position: fixed; inset: 0; } #boot::after { content: ''; position: absolute; top: 16px; left: 8px; width: 36px; height: 36px; }</style><div class='boot-bar'><i></i></div></div>"
        harness.html = { FakeConsole.html(title: $0.name, rail: true, content: boot) }
        harness.show()
        harness.evaluate("document.documentElement.setAttribute('data-boot', ''); document.body.append(document.getElementById('boot')); document.querySelector('[data-app-frame]').remove()")
        harness.settle { harness.string("String(document.documentElement.hasAttribute('data-shell-beside') && !document.querySelector('[data-app-frame]'))") == "true" }
        XCTAssertEqual(harness.string("getComputedStyle(document.getElementById('boot'), '::after').top"), "60px")
        XCTAssertEqual(harness.string("getComputedStyle(document.querySelector('.boot-bar')).height"), "52px")
        XCTAssertEqual(harness.string("String(innerHeight - document.getElementById('boot').getBoundingClientRect().bottom)"), "8")
    }

    // The widest sheet is 800px, and zoomed out more of it fits beside the window's buttons, which keep their size.
    func testBesideARailNoSheetReachesTheWindowsButtonsAtAnyWidth() {
        open(size: NSSize(width: 600, height: 700), rail: true)
        let left = { CGFloat(Double(self.harness.string("String(document.getElementById('sheet').getBoundingClientRect().left)")) ?? .nan) }
        harness.evaluate("document.getElementById('sheet').style.width = '800px'")
        let page = harness.controller.currentPage!
        let forward = { self.harness.fromTop(self.harness.titlebarButton(#selector(MainWindowController.goForward(_:)))).maxX }
        for (level, width, under) in [(1, 600, true), (1, 1000, true), (1, 1024, false), (1, 1440, false), (0.75, 780, true), (0.75, 870, false)] as [(CGFloat, CGFloat, Bool)] {
            while page.webView.pageZoom != level { page.zoom(by: level < page.webView.pageZoom ? -1 : 1) }
            harness.resize(to: NSSize(width: width, height: 700))
            let band = (harness.titlebar.height / level).rounded()
            harness.settle { self.harness.string("String(innerWidth)") == "\(Int(width / level))" && self.top("sheet") == (under ? band : 8) }
            XCTAssertEqual(top("sheet"), under ? band : 8, "\(width) at \(level)")
            if !under { XCTAssertGreaterThanOrEqual(left() * level, forward(), "\(width) at \(level)") }
        }
        page.zoom(by: nil)
    }

    func testATallDialogInAShortWindowStaysBelowTheWindowButtons() {
        open(size: NSSize(width: 800, height: 460))
        XCTAssertGreaterThanOrEqual(top("dialog"), buttonsBottom)
        XCTAssertEqual(top("dialog"), harness.titlebar.height)
    }
}

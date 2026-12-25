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

    // Beside a rail the buttons follow the panel, which can be 280px wide, and the widest sheet is 800px.
    func testBesideARailNoSheetReachesTheWindowsButtonsAtAnyWidth() {
        open(size: NSSize(width: 600, height: 700), rail: true)
        let left = { CGFloat(Double(self.harness.string("String(document.getElementById('sheet').getBoundingClientRect().left)")) ?? .nan) }
        harness.evaluate("document.getElementById('sheet').style.width = '800px'")
        for (width, under) in [(600, true), (900, true), (1000, true), (1100, true), (1240, true), (1280, false), (1440, false)] as [(CGFloat, Bool)] {
            harness.resize(to: NSSize(width: width, height: 700))
            harness.settle { self.harness.string("String(innerWidth)") == "\(Int(width))" }
            XCTAssertEqual(top("sheet"), under ? harness.titlebar.height : 8, "\(width)")
            guard !under else { continue }
            let widest = harness.titlebar.axis * 2 + 280
            XCTAssertGreaterThanOrEqual(left(), widest + Titlebar.lineEdge + 2 * Titlebar.buttonSize + Titlebar.buttonGap, "\(width)")
        }
    }

    func testATallDialogInAShortWindowStaysBelowTheWindowButtons() {
        open(size: NSSize(width: 800, height: 460))
        XCTAssertGreaterThanOrEqual(top("dialog"), buttonsBottom)
        XCTAssertEqual(top("dialog"), harness.titlebar.height)
    }
}

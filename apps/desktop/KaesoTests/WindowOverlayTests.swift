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

    private func open(size: NSSize) {
        harness = WindowHarness(style: .solid, size: size)
        harness.html = { FakeConsole.html(title: $0.name, content: Self.overlays) }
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

    func testATallDialogInAShortWindowStaysBelowTheWindowButtons() {
        open(size: NSSize(width: 800, height: 460))
        XCTAssertGreaterThanOrEqual(top("dialog"), buttonsBottom)
        XCTAssertEqual(top("dialog"), harness.titlebar.height)
    }
}

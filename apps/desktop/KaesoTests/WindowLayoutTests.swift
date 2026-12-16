import AppKit
import XCTest
@testable import Kaeso

final class WindowLayoutTests: XCTestCase {
    // The title bar's height comes from AppKit; any value stands in for it here.
    private let titlebar: CGFloat = 52

    func testAWideWindowSetsTheCardInsideTheWindowBelowTheTitleBar() {
        let layout = ChromeLayout.make(zoom: 1, width: 1320, showsConsole: true, titlebar: titlebar)
        XCTAssertEqual(layout.titlebar, 52)
        XCTAssertEqual(layout.inset, 8)
        XCTAssertEqual(layout.radius, 14)
        XCTAssertEqual(layout.contentTop, 52)
    }

    func testANarrowWindowFollowsThePhoneBarWithoutTheCard() {
        let layout = ChromeLayout.make(zoom: 1, width: 900, showsConsole: true, titlebar: titlebar)
        XCTAssertEqual(layout.inset, 0)
        XCTAssertEqual(layout.titlebar, 52)
    }

    func testTheBreakpointIsTheConsolesInCSSPixels() {
        XCTAssertTrue(ChromeLayout.isWide(width: 1024, zoom: 1))
        XCTAssertFalse(ChromeLayout.isWide(width: 1023, zoom: 1))
        XCTAssertFalse(ChromeLayout.isWide(width: 1200, zoom: 1.25))
        XCTAssertTrue(ChromeLayout.isWide(width: 1280, zoom: 1.25))
        XCTAssertTrue(ChromeLayout.isWide(width: 1024, zoom: 0))
    }

    func testPageZoomScalesTheCardButNeverTheTitleBar() {
        let layout = ChromeLayout.make(zoom: 1.25, width: 1600, showsConsole: true, titlebar: titlebar)
        XCTAssertEqual(layout.titlebar, 52)
        XCTAssertEqual(layout.inset, 10)
        XCTAssertEqual(layout.radius, 17.5)
        XCTAssertEqual(ChromeLayout.make(zoom: 0, width: 1600, showsConsole: true, titlebar: titlebar).zoom, 1)
    }

    func testAnotherTitleBarHeightMovesOnlyWhereThePageStarts() {
        let layout = ChromeLayout.make(zoom: 1, width: 1320, showsConsole: true, titlebar: 38)
        XCTAssertEqual(layout.contentTop, 38)
        XCTAssertEqual(layout.inset, 8)
        XCTAssertEqual(layout.geometry(leading: 160), ShellGeometry(titlebar: 38, leading: 160))
    }

    func testPagesWithoutTheConsoleGetNoCard() {
        let layout = ChromeLayout.make(zoom: 1, width: 1320, showsConsole: false, titlebar: titlebar)
        XCTAssertEqual(layout.inset, 0)
        XCTAssertEqual(layout.titlebar, 52)
    }

    func testTheGeometryThePageGetsIsInCSSPixels() {
        let wide = ChromeLayout.make(zoom: 1.25, width: 1600, showsConsole: true, titlebar: titlebar)
        XCTAssertEqual(wide.geometry(leading: 200), ShellGeometry(titlebar: 42, leading: 160, control: 22))
        let narrow = ChromeLayout.make(zoom: 1, width: 900, showsConsole: true, titlebar: titlebar)
        XCTAssertEqual(narrow.geometry(leading: 198), ShellGeometry(titlebar: 52, leading: 198))
    }

    // The page rounds the title bar to whole CSS pixels; the window's own views start where the page does.
    func testAZoomedPageStartsWhereItsWholeCSSPixelsEnd() {
        let layout = ChromeLayout.make(zoom: 1.25, width: 1600, showsConsole: true, titlebar: titlebar)
        XCTAssertEqual(layout.contentTop, 52.5)
        XCTAssertEqual(ChromeLayout.make(zoom: 0.75, width: 1600, showsConsole: true, titlebar: titlebar).contentTop, 51.75)
    }

    func testTheCardSitsBelowTheTitleBarBesideTheSidebar() {
        let bounds = NSRect(x: 0, y: 0, width: 1320, height: 860)
        let layout = ChromeLayout.make(zoom: 1, width: 1320, showsConsole: true, titlebar: titlebar)
        XCTAssertEqual(PageCard.frame(in: bounds, layout: layout, sidebar: 248, wide: true), NSRect(x: 248, y: 8, width: 1064, height: 800))
        XCTAssertEqual(PageCard.frame(in: bounds, layout: layout, sidebar: 0, wide: true), NSRect(x: 8, y: 8, width: 1304, height: 800))
        XCTAssertEqual(PageCard.frame(in: bounds, layout: layout, sidebar: 248, wide: false), bounds)
    }

    func testAZoomedCardKeepsItsInsetInCSSPixels() {
        let bounds = NSRect(x: 0, y: 0, width: 1600, height: 900)
        let layout = ChromeLayout.make(zoom: 1.25, width: 1600, showsConsole: true, titlebar: titlebar)
        XCTAssertEqual(PageCard.frame(in: bounds, layout: layout, sidebar: 310, wide: true), NSRect(x: 310, y: 10, width: 1280, height: 837.5))
    }
}

final class WindowTitleTests: XCTestCase {
    func testTheConsoleNamesItsPage() {
        XCTAssertEqual(WindowTitle.text(pageTitle: "Overview · Kaeso", instanceName: "Northwind", mode: .console, failed: false), "Overview · Kaeso")
        XCTAssertEqual(WindowTitle.text(pageTitle: "Sign in", instanceName: "Northwind", mode: .publicPage, failed: false), "Sign in")
    }

    func testOtherwiseTheInstanceNamesTheWindow() {
        XCTAssertEqual(WindowTitle.text(pageTitle: "Overview", instanceName: "Northwind", mode: .loading, failed: false), "Northwind")
        XCTAssertEqual(WindowTitle.text(pageTitle: "Identity provider", instanceName: "Northwind", mode: .foreign, failed: false), "Northwind")
        XCTAssertEqual(WindowTitle.text(pageTitle: "Overview", instanceName: "Northwind", mode: .console, failed: true), "Northwind")
        XCTAssertEqual(WindowTitle.text(pageTitle: "  ", instanceName: "Northwind", mode: .console, failed: false), "Northwind")
        XCTAssertEqual(WindowTitle.text(pageTitle: nil, instanceName: "Northwind", mode: .console, failed: false), "Northwind")
    }

    func testWithoutAnInstanceTheWindowIsKaeso() {
        XCTAssertEqual(WindowTitle.text(pageTitle: "Overview", instanceName: nil, mode: .console, failed: false), "Kaeso")
    }
}

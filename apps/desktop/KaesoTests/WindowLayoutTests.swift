import AppKit
import XCTest
@testable import Kaeso

final class WindowLayoutTests: XCTestCase {
    func testAWideWindowSetsTheControlsIntoTheCard() {
        let layout = ChromeLayout.make(zoom: 1, width: 1320, showsConsole: true)
        XCTAssertEqual(layout.inset, 8)
        XCTAssertEqual(layout.center, 34)
        XCTAssertEqual(layout.band, 60)
        XCTAssertEqual(layout.radius, 14)
    }

    func testANarrowWindowFollowsThePhoneBarWithoutTheCard() {
        let layout = ChromeLayout.make(zoom: 1, width: 900, showsConsole: true)
        XCTAssertEqual(layout.inset, 0)
        XCTAssertEqual(layout.center, 26)
    }

    func testTheBreakpointIsTheConsolesInCSSPixels() {
        XCTAssertTrue(ChromeLayout.isWide(width: 1024, zoom: 1))
        XCTAssertFalse(ChromeLayout.isWide(width: 1023, zoom: 1))
        XCTAssertFalse(ChromeLayout.isWide(width: 1200, zoom: 1.25))
        XCTAssertTrue(ChromeLayout.isWide(width: 1280, zoom: 1.25))
        XCTAssertTrue(ChromeLayout.isWide(width: 1024, zoom: 0))
    }

    func testPageZoomScalesTheHeaderAndTheCard() {
        let layout = ChromeLayout.make(zoom: 1.25, width: 1600, showsConsole: true)
        XCTAssertEqual(layout.inset, 10)
        XCTAssertEqual(layout.center, 42.5)
        XCTAssertEqual(layout.band, 75)
        XCTAssertEqual(layout.radius, 17.5)
    }

    func testPagesWithoutTheConsoleGetNoCard() {
        let layout = ChromeLayout.make(zoom: 1, width: 1320, showsConsole: false)
        XCTAssertEqual(layout.inset, 0)
        XCTAssertEqual(layout.center, 26)
    }

    func testTheGeometryThePageGetsIsInCSSPixels() {
        let wide = ChromeLayout.make(zoom: 1.25, width: 1600, showsConsole: true)
        XCTAssertEqual(wide.geometry(leading: 200), ShellGeometry(titlebar: 60, leading: 160))
        let narrow = ChromeLayout.make(zoom: 1, width: 900, showsConsole: true)
        XCTAssertEqual(narrow.geometry(leading: 194), ShellGeometry(titlebar: 52, leading: 194))
    }

    func testTheCardSitsBesideTheSidebar() {
        let bounds = NSRect(x: 0, y: 0, width: 1320, height: 860)
        let layout = ChromeLayout.make(zoom: 1, width: 1320, showsConsole: true)
        XCTAssertEqual(PageCard.frame(in: bounds, layout: layout, sidebar: 248, wide: true), NSRect(x: 248, y: 8, width: 1064, height: 844))
        XCTAssertEqual(PageCard.frame(in: bounds, layout: layout, sidebar: 0, wide: true), NSRect(x: 8, y: 8, width: 1304, height: 844))
        XCTAssertEqual(PageCard.frame(in: bounds, layout: layout, sidebar: 248, wide: false), bounds)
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

import AppKit
import XCTest
@testable import Kaeso

final class WindowLayoutTests: XCTestCase {
    // The title bar's height comes from AppKit; any value stands in for it here.
    private let titlebar: CGFloat = 52

    func testThePageFillsTheWindowBesideTheSidebarUpToItsTopEdge() {
        let bounds = NSRect(x: 0, y: 0, width: 1320, height: 860)
        XCTAssertEqual(ChromeLayout.page(in: bounds, sidebar: 248), NSRect(x: 248, y: 0, width: 1072, height: 860))
        XCTAssertEqual(ChromeLayout.page(in: bounds, sidebar: 0), bounds)
        XCTAssertEqual(ChromeLayout.page(in: bounds, sidebar: 1400).width, 0)
    }

    func testTheBreakpointIsTheConsolesInCSSPixels() {
        XCTAssertTrue(ChromeLayout.isWide(width: 1024, zoom: 1))
        XCTAssertFalse(ChromeLayout.isWide(width: 1023, zoom: 1))
        XCTAssertFalse(ChromeLayout.isWide(width: 1200, zoom: 1.25))
        XCTAssertTrue(ChromeLayout.isWide(width: 1280, zoom: 1.25))
        XCTAssertTrue(ChromeLayout.isWide(width: 1024, zoom: 0))
    }

    func testPageZoomNeverScalesTheTitleBar() {
        XCTAssertEqual(ChromeLayout.make(zoom: 1.25, titlebar: titlebar).titlebar, 52)
        XCTAssertEqual(ChromeLayout.make(zoom: 0, titlebar: titlebar).zoom, 1)
    }

    func testTheGeometryThePageGetsIsInCSSPixels() {
        XCTAssertEqual(ChromeLayout.make(zoom: 1, titlebar: 38).geometry(leading: 160), ShellGeometry(titlebar: 38, leading: 160))
        XCTAssertEqual(ChromeLayout.make(zoom: 1.25, titlebar: titlebar).geometry(leading: 200), ShellGeometry(titlebar: 42, leading: 160))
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

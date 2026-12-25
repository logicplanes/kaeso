import AppKit
import XCTest
@testable import Kaeso

@MainActor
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
        XCTAssertFalse(ChromeLayout.docks(width: 959, zoom: 1))
        XCTAssertTrue(ChromeLayout.docks(width: 960, zoom: 1))
        XCTAssertFalse(ChromeLayout.docks(width: 1199, zoom: 1.25))
    }

    func testPageZoomNeverScalesTheTitleBar() {
        XCTAssertEqual(ChromeLayout.make(zoom: 1.25, titlebar: titlebar).titlebar, 52)
        XCTAssertEqual(ChromeLayout.make(zoom: 0, titlebar: titlebar).zoom, 1)
    }

    func testTheGeometryThePageGetsIsInCSSPixels() {
        let whole = ChromeLayout.make(zoom: 1, titlebar: 38).geometry(leading: 160, card: .always)
        XCTAssertEqual(whole, ShellGeometry(titlebar: 38, leading: 160, rail: 52, inset: 8, corner: Card.radius, card: .always))
        let zoomedIn = ChromeLayout.make(zoom: 1.25, titlebar: titlebar).geometry(leading: 200, card: .never)
        XCTAssertEqual(zoomedIn, ShellGeometry(titlebar: 42, leading: 160, rail: 52, inset: 6.4, corner: Card.radius / 1.25))
        let zoomedOut = ChromeLayout.make(zoom: 0.5, titlebar: titlebar).geometry(leading: 200, card: .never)
        XCTAssertEqual(zoomedOut, ShellGeometry(titlebar: 104, leading: 400, rail: 104, inset: 16, corner: Card.radius / 0.5))
    }

    func testTheCardLiesUnderTheTitleBarWithTheSameRoomAtTheRightAsAtTheBottom() {
        let window = NSRect(x: 0, y: 0, width: 1440, height: 900)
        let layout = ChromeLayout.make(zoom: 1, titlebar: titlebar)
        XCTAssertEqual(layout.card(in: window, beside: 52), NSRect(x: 52, y: 8, width: 1380, height: 840))
        XCTAssertEqual(layout.card(in: NSRect(x: 0, y: 0, width: 40, height: 10), beside: 52).size, .zero)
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

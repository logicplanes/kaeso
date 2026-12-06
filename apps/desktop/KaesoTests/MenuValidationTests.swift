import XCTest
@testable import Kaeso

@MainActor
final class MenuValidationTests: XCTestCase {
    private typealias Window = MainWindowController

    private var console: MenuState {
        MenuState(instance: true, mode: .console, failed: false, canGoBack: true, canGoForward: false, sidebarShown: true, zoom: 1, findText: false)
    }

    func testWithoutAnInstanceInFrontThePageCommandsAreOff() {
        let none = MenuState()
        for action in [#selector(Window.goBack(_:)), #selector(Window.reloadPage(_:)), #selector(Window.toggleSidebar(_:)), #selector(Window.zoomIn(_:)),
                       #selector(Window.showFind(_:)), #selector(Window.printPage(_:)), #selector(Window.openSettings(_:)), #selector(Window.copyAddress(_:))] {
            XCTAssertFalse(none.enables(action), NSStringFromSelector(action))
        }
    }

    func testBackAndForwardFollowTheHistory() {
        XCTAssertTrue(console.enables(#selector(Window.goBack(_:))))
        XCTAssertFalse(console.enables(#selector(Window.goForward(_:))))
    }

    func testTheSidebarItemSaysWhatItWillDo() {
        XCTAssertEqual(console.sidebarTitle, "Hide Sidebar")
        var collapsed = console
        collapsed.sidebarShown = false
        XCTAssertEqual(collapsed.sidebarTitle, "Show Sidebar")
        XCTAssertEqual(MenuState().sidebarTitle, "Show Sidebar")
    }

    func testTheSidebarBelongsToTheConsole() {
        XCTAssertTrue(console.enables(#selector(Window.toggleSidebar(_:))))
        var signIn = console
        signIn.mode = .publicPage
        XCTAssertFalse(signIn.enables(#selector(Window.toggleSidebar(_:))))
        var failed = console
        failed.failed = true
        XCTAssertFalse(failed.enables(#selector(Window.toggleSidebar(_:))))
    }

    func testAProblemPageCanBeReloadedButNotZoomedFoundOrPrinted() {
        var failed = console
        failed.failed = true
        failed.mode = .loading
        XCTAssertTrue(failed.enables(#selector(Window.reloadPage(_:))))
        XCTAssertTrue(failed.enables(#selector(Window.openSettings(_:))))
        XCTAssertFalse(failed.enables(#selector(Window.zoomIn(_:))))
        XCTAssertFalse(failed.enables(#selector(Window.showFind(_:))))
        XCTAssertFalse(failed.enables(#selector(Window.printPage(_:))))
    }

    func testZoomStopsAtItsLimits() {
        XCTAssertFalse(console.enables(#selector(Window.actualSize(_:))))
        var largest = console
        largest.zoom = Zoom.levels.last!
        XCTAssertFalse(largest.enables(#selector(Window.zoomIn(_:))))
        XCTAssertTrue(largest.enables(#selector(Window.zoomOut(_:))))
        XCTAssertTrue(largest.enables(#selector(Window.actualSize(_:))))
        var smallest = console
        smallest.zoom = Zoom.levels.first!
        XCTAssertFalse(smallest.enables(#selector(Window.zoomOut(_:))))
    }

    func testFindNextNeedsSomethingToFind() {
        XCTAssertTrue(console.enables(#selector(Window.showFind(_:))))
        XCTAssertFalse(console.enables(#selector(Window.findNext(_:))))
        var searching = console
        searching.findText = true
        XCTAssertTrue(searching.enables(#selector(Window.findNext(_:))))
        XCTAssertTrue(searching.enables(#selector(Window.findPrevious(_:))))
    }

    func testCommandsThePageDoesntOwnStayOn() {
        XCTAssertTrue(MenuState().enables(#selector(NSWindow.performClose(_:))))
        XCTAssertTrue(MenuState().enables(nil))
    }
}

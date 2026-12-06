import AppKit
import WebKit
import XCTest
@testable import Kaeso

@MainActor
final class WindowStateTests: XCTestCase {
    private var harness: WindowHarness!

    override func tearDown() async throws {
        await harness?.tearDown()
        harness = nil
    }

    func testEachInstanceKeepsItsPageAndZoomWhileSwitching() {
        harness = WindowHarness(style: .solid)
        harness.installMenuBar()
        let northwind = harness.show(0)
        harness.press("+")
        harness.evaluate("history.pushState({}, '', '/requests')")
        let contoso = harness.show(1)
        XCTAssertEqual(contoso.webView.pageZoom, 1)

        harness.press("1")
        XCTAssertTrue(harness.controller.currentPage === northwind)
        XCTAssertEqual(northwind.webView.pageZoom, 1.1)
        XCTAssertEqual(harness.string("location.pathname"), "/requests")
        harness.press("2")
        XCTAssertTrue(harness.controller.currentPage === contoso)
        XCTAssertEqual(contoso.webView.pageZoom, 1)
    }

    func testAPageOpenedAgainComesBackAtItsZoom() {
        harness = WindowHarness(style: .solid, names: ["Northwind", "Contoso", "Fabrikam", "Tailspin", "Wingtip", "Litware"])
        harness.installMenuBar()
        harness.show(0)
        harness.press("-")
        for index in 1...5 { harness.show(index) }
        let reopened = harness.show(0)
        XCTAssertEqual(reopened.webView.pageZoom, 0.9)
    }

    func testRemovingAnInstanceForgetsItsZoomAndLook() {
        harness = WindowHarness(style: .solid)
        harness.installMenuBar()
        let page = harness.show(0)
        harness.press("+")
        let id = page.instance.id
        XCTAssertEqual(Zoom.level(for: id, in: harness.suite.defaults), 1.1)
        XCTAssertNotNil(PageMemory(defaults: harness.suite.defaults)[id])

        harness.store.remove(id)
        XCTAssertNil(harness.suite.defaults.object(forKey: "zoom.\(id.uuidString)"))
        XCTAssertEqual(Zoom.level(for: id, in: harness.suite.defaults), 1)
        XCTAssertNil(PageMemory(defaults: harness.suite.defaults)[id])
        XCTAssertNil(harness.controller.currentPage)
    }

    func testAClosedPageIsFreedAndStopsWaitingForTheNetwork() {
        harness = WindowHarness(style: .solid, names: ["Northwind", "Contoso", "Fabrikam", "Tailspin", "Wingtip"])
        weak var first: InstancePage?
        autoreleasepool {
            let page = harness.show(0)
            page.recordFailure(URLError(.notConnectedToInternet), provisional: true)
            XCTAssertTrue(page.isWaiting)
            first = page
            for index in 1...4 { harness.show(index) }
            XCTAssertFalse(page.isWaiting)
        }
        harness.settle { first == nil }
        XCTAssertNil(first)
    }

    func testTheWindowComesBackWhereItWasLeft() throws {
        let suite = DefaultsSuite()
        defer { suite.remove() }
        let screen = try XCTUnwrap(NSScreen.main).visibleFrame
        let frame = NSRect(x: screen.minX + 40, y: screen.minY + 30, width: 900, height: 620)
        let store = InstanceStore(defaults: suite.defaults)
        let appearance = AppearanceSettings(defaults: suite.defaults, reduceTransparency: { false })
        let standardBefore = UserDefaults.standard.dictionaryRepresentation().keys.filter { $0.hasPrefix("NSWindow Frame") }.sorted()

        let first = MainWindowController(store: store, appearance: appearance, defaults: suite.defaults)
        first.window?.setFrame(frame, display: false)
        let second = MainWindowController(store: store, appearance: appearance, defaults: suite.defaults)
        XCTAssertEqual(second.window?.frame, frame)
        XCTAssertNotNil(suite.defaults.string(forKey: WindowFrameKeeper.key(second.frameKeeper.name)))
        XCTAssertEqual(UserDefaults.standard.dictionaryRepresentation().keys.filter { $0.hasPrefix("NSWindow Frame") }.sorted(), standardBefore)
    }

    func testAFrameFromBeforeFramesPerDisplayStillCountsOnce() throws {
        let suite = DefaultsSuite()
        defer { suite.remove() }
        let screen = try XCTUnwrap(NSScreen.main).visibleFrame
        let frame = NSRect(x: screen.minX + 60, y: screen.minY + 50, width: 880, height: 600)
        // Written by AppKit itself, as those versions did: its screen part isn't the visible frame when the Dock is at the bottom.
        let earlier = NSWindow(contentRect: frame, styleMask: [.titled, .resizable], backing: .buffered, defer: true)
        earlier.setFrame(frame, display: false)
        suite.defaults.set(earlier.frameDescriptor, forKey: WindowFrameKeeper.key("Main"))
        let controller = MainWindowController(store: InstanceStore(defaults: suite.defaults), appearance: AppearanceSettings(defaults: suite.defaults, reduceTransparency: { false }), defaults: suite.defaults)
        XCTAssertEqual(controller.window?.frame, frame)
    }

    func testAProblemIsAnnouncedOnceAndHidesTheBlankPageFromVoiceOver() {
        harness = WindowHarness(style: .solid)
        let page = harness.show()
        var announced: [String] = []
        page.announce = { announced.append($0) }
        XCTAssertTrue(page.accessibilityChildren()?.contains { ($0 as AnyObject) === page.webView } ?? false)

        page.recordFailure(URLError(.cannotFindHost), provisional: true)
        page.recordFailure(URLError(.cannotFindHost), provisional: true)
        XCTAssertEqual(announced, [String(localized: "Can’t find \(page.instance.host)")])
        XCTAssertFalse(page.accessibilityChildren()?.contains { ($0 as AnyObject) === page.webView } ?? true)

        page.recordFailure(URLError(.timedOut), provisional: true)
        XCTAssertEqual(announced.count, 2)
    }

    func testTheProgressBarIsThereForVoiceOverOnlyWhileItShows() {
        let bar = LoadProgressBar(frame: NSRect(x: 0, y: 0, width: 400, height: 2))
        XCTAssertFalse(bar.isAccessibilityElement())
        XCTAssertEqual(bar.accessibilityRole(), .progressIndicator)
        bar.update(loading: true, progress: 0.4)
        let deadline = Date.now.addingTimeInterval(3)
        while !bar.isAccessibilityElement(), Date.now < deadline { RunLoop.main.run(until: .now.addingTimeInterval(0.01)) }
        XCTAssertTrue(bar.isAccessibilityElement())
        XCTAssertEqual(bar.accessibilityValue() as? NSNumber, 0.4)
        bar.update(loading: false, progress: 1)
        XCTAssertFalse(bar.isAccessibilityElement())
    }

    func testTheTitlebarButtonsShowAFocusRingInTheirOwnShape() {
        harness = WindowHarness(style: .solid)
        harness.show()
        let button = harness.titlebarButton(#selector(MainWindowController.goBack(_:)))
        XCTAssertNotEqual(button.focusRingType, .none)
        XCTAssertEqual(button.focusRingMaskBounds, button.bounds)
        XCTAssertEqual(button.cell?.accessibilityRole(), .button)
        XCTAssertEqual(button.accessibilityLabel(), String(localized: "Back"))
        XCTAssertEqual(button.toolTip, "\(String(localized: "Back")) (⌘[)")
        XCTAssertEqual(harness.titlebarButton(#selector(MainWindowController.goForward(_:))).toolTip, "\(String(localized: "Forward")) (⌘])")
    }

    func testAPopupAsksForTextAndFilesLikeTheConsole() {
        let configuration = WKWebViewConfiguration()
        let popup = PopupWindowController(configuration: configuration, features: WKWindowFeatures(), parent: nil, instance: .example("Northwind", url: "https://kaeso.example.com"))
        defer { popup.close() }
        XCTAssertTrue(popup.responds(to: #selector(WKUIDelegate.webView(_:runJavaScriptTextInputPanelWithPrompt:defaultText:initiatedByFrame:completionHandler:))))
        XCTAssertTrue(popup.responds(to: #selector(WKUIDelegate.webView(_:runOpenPanelWith:initiatedByFrame:completionHandler:))))
    }
}

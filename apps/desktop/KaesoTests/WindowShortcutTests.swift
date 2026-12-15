import AppKit
import WebKit
import XCTest
@testable import Kaeso

// Every shortcut the desktop app page of the documentation lists, pressed through the real menu bar.
@MainActor
final class WindowShortcutTests: XCTestCase {
    private var harness: WindowHarness!

    override func setUp() async throws {
        harness = WindowHarness(style: .solid)
        harness.installMenuBar()
    }

    override func tearDown() async throws {
        await harness?.tearDown()
        harness = nil
    }

    private var page: InstancePage { harness.controller.currentPage! }

    private func item(for key: String, _ modifiers: NSEvent.ModifierFlags) -> NSMenuItem? {
        harness.item(for: key, modifiers)
    }

    func testTheNumberShortcutsOpenTheFirstNineInstancesBeforeTheMenuWasOpened() {
        harness.show()
        XCTAssertEqual(harness.sent { harness.press("2", [.control, .command]) }, ["Contoso"])
        XCTAssertEqual(page.instance.name, "Contoso")
        harness.press("3", [.control, .command])
        XCTAssertEqual(page.instance.name, "Fabrikam")
        XCTAssertEqual(harness.commands.openedInstances, Array(harness.store.instances.map(\.id).suffix(2)))
    }

    func testTheNumberShortcutsFollowInstancesAddedAndRemoved() {
        harness.show()
        let added = harness.store.add(url: URL(string: "https://tailspin.example.com")!, name: "Tailspin")
        harness.press("4", [.control, .command])
        XCTAssertEqual(page.instance.id, added.id)

        harness.store.remove(harness.store.instances[1].id)
        harness.press("2", [.control, .command])
        XCTAssertEqual(page.instance.name, "Fabrikam")
        XCTAssertFalse(harness.press("4", [.control, .command]))
    }

    func testSwitchAndAddGoToTheSelector() {
        harness.show()
        XCTAssertEqual(harness.sent { harness.press("o", [.command, .shift]) }, [String(localized: "Switch Instance…")])
        XCTAssertEqual(harness.commands.switches, 1)
        XCTAssertEqual(harness.sent { harness.press("n", [.command, .shift]) }, [String(localized: "Add Instance…")])
        XCTAssertEqual(harness.commands.adds, 1)
    }

    func testOpenInBrowserAndCopyAddressUseThePagesAddress() {
        harness.show()
        harness.evaluate("history.pushState({}, '', '/requests?range=7d')")
        harness.settle { self.page.webView.url?.path() == "/requests" }

        harness.press("o", [.command, .option])
        XCTAssertEqual(harness.opened, [URL(string: "https://northwind.example.com/requests?range=7d")!])

        harness.press("c", [.command, .option, .shift])
        XCTAssertEqual(harness.pasteboard.string(forType: .string), "https://northwind.example.com/requests?range=7d")
    }

    func testBackAndForwardGoToThePageAndWaitForHistory() {
        harness.show()
        XCTAssertTrue(harness.sent { harness.press("[") }.isEmpty, "there is nothing to go back to")
        XCTAssertTrue(harness.sent { harness.press("]") }.isEmpty, "there is nothing to go forward to")
        for (key, action) in [("[", #selector(MainWindowController.goBack(_:))), ("]", #selector(MainWindowController.goForward(_:)))] {
            let item = item(for: key, .command)
            XCTAssertEqual(item?.action, action)
            XCTAssertTrue(item?.target === harness.controller)
        }
    }

    // The test's proxy refuses the instance's address, so a reload that reached the instance ends on the problem screen.
    func testReloadGoesBackToTheInstance() {
        for (index, modifiers, title) in [(0, NSEvent.ModifierFlags.command, "Reload Page"), (1, [.command, .shift], "Reload from the Instance")] {
            let page = harness.show(index)
            XCTAssertEqual(harness.sent { harness.press("r", modifiers) }, [String(localized: String.LocalizationValue(title))])
            harness.settle { page.problem != nil }
            XCTAssertNotNil(page.problem, title)
        }
    }

    func testFindShowsTheBarAndFindNextWorksWithTheBarClosed() throws {
        harness.show()
        let bar = try XCTUnwrap(harness.window.contentView?.firstDescendant { $0 is FindBar } as? FindBar)
        XCTAssertTrue(harness.sent { harness.press("g") }.isEmpty, "nothing to find yet")

        harness.press("f")
        XCTAssertTrue(bar.isShown)
        bar.close(nil)
        harness.findPasteboard.clearContents()
        harness.findPasteboard.setString("find me", forType: .string)

        XCTAssertEqual(harness.sent { harness.press("g") }, [String(localized: "Find Next")])
        XCTAssertTrue(bar.isShown)
        XCTAssertEqual(bar.text, "find me")
        harness.settle { self.harness.string("String(getSelection())").lowercased() == "find me" }
        XCTAssertEqual(harness.string("String(getSelection())").lowercased(), "find me")

        XCTAssertEqual(harness.sent { harness.press("g", [.command, .shift]) }, [String(localized: "Find Previous")])
    }

    func testUseSelectionForFindSearchesTheSelectedText() throws {
        harness.show()
        harness.evaluate("""
        (() => {
          const text = document.querySelector('main p').firstChild;
          const range = document.createRange();
          range.setStart(text, 0);
          range.setEnd(text, 8);
          getSelection().removeAllRanges();
          getSelection().addRange(range);
        })()
        """)
        XCTAssertEqual(harness.string("String(getSelection())"), "Requests")
        XCTAssertEqual(harness.sent { harness.press("e") }, [String(localized: "Use Selection for Find")])
        let bar = try XCTUnwrap(harness.window.contentView?.firstDescendant { $0 is FindBar } as? FindBar)
        harness.settle { bar.isShown }
        XCTAssertEqual(bar.text, "Requests")
        XCTAssertEqual(harness.findPasteboard.string(forType: .string), "Requests")
    }

    func testZoomStepsAndComesBackToActualSize() {
        harness.show()
        let id = page.instance.id
        harness.press("+")
        XCTAssertEqual(page.webView.pageZoom, 1.1)
        harness.press("=")
        XCTAssertEqual(page.webView.pageZoom, 1.25)
        harness.press("-")
        XCTAssertEqual(page.webView.pageZoom, 1.1)
        XCTAssertEqual(Zoom.level(for: id, in: harness.suite.defaults), 1.1)
        harness.press("0")
        XCTAssertEqual(page.webView.pageZoom, 1)
        XCTAssertTrue(harness.sent { harness.press("0") }.isEmpty, "actual size is off at actual size")
    }

    func testPrintPrintsThePageAtItsSize() throws {
        harness.show()
        harness.press("p")
        let operation = try XCTUnwrap(harness.printed.first)
        XCTAssertEqual(operation.view?.frame.size, page.webView.bounds.size)
    }

    func testTheSidebarShortcutFoldsTheSidebar() {
        harness.show()
        XCTAssertEqual(harness.sent { harness.press("s", [.command, .control]) }, [String(localized: "Hide Sidebar")])
        harness.settle { self.page.sidebarCollapsed }
        XCTAssertTrue(page.sidebarCollapsed)
    }

    func testSettingsOpenTheAppearanceSettingsInsideTheConsole() {
        harness.show()
        harness.press(",")
        harness.settle { self.harness.string("location.pathname") == "/settings/account/appearance" }
        XCTAssertEqual(harness.string("location.pathname"), "/settings/account/appearance")
        XCTAssertEqual(page.mode, .console)
    }

    func testSettingsBringBackAClosedWindow() {
        harness.show()
        harness.controller.isInFront = { $0.isVisible }
        harness.window.performClose(nil)
        XCTAssertFalse(harness.window.isVisible)
        harness.press(",")
        harness.settle { self.harness.string("location.pathname") == "/settings/account/appearance" }
        XCTAssertEqual(harness.string("location.pathname"), "/settings/account/appearance")
        XCTAssertTrue(harness.window.isVisible)
    }

    func testSettingsStayOffWhileTheSelectorIsOpen() {
        harness.show()
        harness.controller.isInFront = { $0.isVisible }
        harness.window.performClose(nil)
        harness.store.showSelector()
        harness.press(",")
        XCTAssertFalse(harness.window.isVisible)
    }

    func testHelpOpensTheDocumentation() {
        harness.show()
        harness.press("?", [.command, .shift])
        XCTAssertEqual(harness.commands.help, 1)
    }

    // These go to the window or the app through the responder chain, as in every Mac app; pressing them here would close,
    // fill or quit the test host.
    func testCloseFullScreenMinimizeAndQuitAreTheSystemsOwn() {
        let expected: [(String, NSEvent.ModifierFlags, Selector)] = [
            ("w", [.command, .shift], #selector(NSWindow.performClose(_:))),
            ("f", [.command, .control], #selector(NSWindow.toggleFullScreen(_:))),
            ("m", .command, #selector(NSWindow.performMiniaturize(_:))),
            ("q", .command, #selector(NSApplication.terminate(_:))),
        ]
        for (key, modifiers, action) in expected {
            let item = item(for: key, modifiers)
            XCTAssertEqual(item?.action, action, key)
            XCTAssertNil(item?.target, key)
        }
        XCTAssertTrue(harness.window.responds(to: #selector(NSWindow.toggleFullScreen(_:))))
        XCTAssertTrue(harness.window.collectionBehavior.contains(.fullScreenPrimary))
    }

    // ⌘W only hides the window, so the pages and their sign-ins are still there when it comes back.
    func testClosingTheWindowKeepsItsPages() {
        let first = harness.show()
        harness.window.performClose(nil)
        XCTAssertFalse(harness.window.isVisible)
        XCTAssertFalse(harness.controller.isShowingInstance)
        harness.controller.show(first.instance.id)
        harness.window.orderFront(nil)
        XCTAssertTrue(harness.controller.currentPage === first)
    }

    func testPageCommandsAreOffWhileThePageShowsAProblem() {
        let page = harness.show()
        page.recordFailure(URLError(.cannotFindHost), provisional: true)
        for (key, modifiers) in [("+", NSEvent.ModifierFlags.command), ("f", .command), ("p", .command), ("s", [.command, .control])] {
            XCTAssertTrue(harness.sent { harness.press(key, modifiers) }.isEmpty, key)
        }
        XCTAssertEqual(harness.sent { harness.press("r") }, [String(localized: "Reload Page")])
    }
}

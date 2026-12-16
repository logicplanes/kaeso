import AppKit
import WebKit
import XCTest
@testable import Kaeso

// The console draws the window's tabs and keeps each one's history; the window's menus, shortcuts and buttons steer them
// through the bridge, and the window keeps them for the next launch.
@MainActor
final class WindowTabTests: XCTestCase {
    private var harness: WindowHarness!
    private var others: [WindowHarness] = []
    private let suite = DefaultsSuite()

    override func setUp() async throws {
        harness = launch()
    }

    override func tearDown() async throws {
        for other in [harness] + others { await other?.tearDown(keepingDefaults: true) }
        harness = nil
        others = []
        suite.remove()
    }

    private static let twoTabs = """
    { current: "b", closed: 1,
      visited: [{ url: "/limits", title: "Limits" }, { url: "/keys", title: "API keys" }, { url: "/usage", title: "" }],
      tabs: [
        { id: "a", url: "/keys", title: "API keys", busy: false, scroll: 0, entries: [{ url: "/keys", title: "API keys" }], index: 0 },
        { id: "b", url: "/limits", title: "Limits", busy: true, scroll: 320, index: 1,
          entries: [{ url: "/usage", title: "Usage" }, { url: "/limits", title: "Limits" }, { url: "/models", title: "Models" }] }
      ] }
    """

    // A console that draws tabs: it reports them as the app gave them back, or as `fresh`, and keeps the app's commands.
    private static func console(_ name: String, fresh: String = twoTabs) -> String {
        FakeConsole.html(title: name, content: """
        <script>
        window.commands = [];
        window.addEventListener("kaeso:shell", (e) => { if (e.detail.type === "tab" || e.detail.type === "history") commands.push(e.detail); });
        window.report = (state) => kaesoShell.post(Object.assign({ type: "tabs" }, state));
        if (window.kaesoShell && kaesoShell.tabs) report(kaesoShell.tabs.saved || \(fresh));
        </script>
        """)
    }

    private func launch(_ html: @escaping (Instance) -> String = { console($0.name) }) -> WindowHarness {
        let harness = WindowHarness(style: .solid, suite: suite)
        harness.html = html
        harness.installMenuBar()
        return harness
    }

    private var page: InstancePage { harness.controller.currentPage! }

    @discardableResult
    private func showTabs(in harness: WindowHarness? = nil) -> InstancePage {
        let harness = harness ?? self.harness!
        let page = harness.show()
        harness.settle { page.tabs != nil }
        XCTAssertNotNil(page.tabs, "the console never reported its tabs")
        return page
    }

    private func commands(in harness: WindowHarness? = nil) -> String {
        (harness ?? self.harness!).string("JSON.stringify(commands)")
    }

    private func report(_ state: String) {
        let before = page.tabs
        harness.evaluate("report(\(state))")
        harness.settle { self.page.tabs != before }
    }

    func testTheMenusAndShortcutsSteerTheConsolesTabs() {
        showTabs()
        harness.press("t")
        harness.press("w")
        harness.press("t", [.command, .shift])
        harness.press("\t", [.control])
        harness.press("\t", [.control, .shift])
        harness.press("3")
        harness.press("9")
        XCTAssertEqual(commands(), """
        [{"action":"new","type":"tab"},{"action":"close","type":"tab"},{"action":"reopen","type":"tab"},{"action":"next","type":"tab"},\
        {"action":"previous","type":"tab"},{"action":"select","number":3,"type":"tab"},{"action":"select","number":9,"type":"tab"}]
        """)
        XCTAssertEqual(harness.item(for: "1", [.command, .control])?.title, "Northwind", "the instances moved to ⌃⌘1–9")
        XCTAssertTrue(harness.window.isVisible)
    }

    func testBackAndForwardGoThroughTheTabInFrontsOwnHistory() throws {
        showTabs()
        let back = harness.titlebarButton(#selector(MainWindowController.goBack(_:)))
        let forward = harness.titlebarButton(#selector(MainWindowController.goForward(_:)))
        XCTAssertEqual([back.isEnabled, forward.isEnabled], [true, true])
        XCTAssertEqual(try XCTUnwrap(back.historyMenu?()).items.map(\.title), ["Usage"])
        XCTAssertEqual(try XCTUnwrap(forward.historyMenu?()).items.map(\.title), ["Models"])

        harness.press("[")
        harness.press("]")
        let menu = try XCTUnwrap(back.historyMenu?())
        menu.performActionForItem(at: 0)
        XCTAssertEqual(commands(), #"[{"action":"back","type":"history"},{"action":"forward","type":"history"},{"action":"go","delta":-1,"type":"history"}]"#)
        XCTAssertFalse(page.webView.canGoBack, "the web view stays on its page")

        report(#"{ current: "a", tabs: [{ id: "a", url: "/keys", title: "API keys", entries: [{ url: "/keys", title: "API keys" }], index: 0 }] }"#)
        XCTAssertEqual([back.isEnabled, forward.isEnabled], [false, false])
        XCTAssertFalse(try XCTUnwrap(harness.item(for: "[", .command)).isEnabled)
    }

    func testTheClockListsTheLastPagesAndOpensOneInTheConsole() throws {
        showTabs()
        let clock = harness.titlebarButton(#selector(MainWindowController.showRecentPages(_:)))
        XCTAssertTrue(clock.isEnabled)
        XCTAssertEqual(clock.accessibilityLabel(), String(localized: "Recent Pages"))
        let menu = try XCTUnwrap(harness.controller.recentPagesMenu())
        XCTAssertEqual(menu.items.map(\.title), ["Limits", "API keys", "/usage"])
        menu.performActionForItem(at: 1)
        XCTAssertEqual(commands(), #"[{"action":"open","type":"history","url":"/keys"}]"#)
    }

    func testTheWindowClosesWithItsLastTab() {
        showTabs()
        report(#"{ current: "a", closed: 0, tabs: [{ id: "a", url: "/keys", title: "API keys", entries: [{ url: "/keys", title: "API keys" }], index: 0 }] }"#)
        XCTAssertFalse(try XCTUnwrap(harness.item(for: "t", [.command, .shift])).isEnabled, "no tab to bring back")
        harness.press("w")
        XCTAssertEqual(commands(), "[]")
        XCTAssertFalse(harness.window.isVisible)
    }

    func testThePageClosesItsWindowWhenItsLastTabIsClosed() {
        showTabs()
        harness.evaluate(#"kaesoShell.post({ type: "close-window" })"#)
        harness.settle { !self.harness.window.isVisible }
        XCTAssertFalse(harness.window.isVisible)
    }

    func testCommandWClosesAnotherWindowThatHasTheKeyboard() {
        showTabs()
        let other = NSWindow(contentRect: NSRect(x: 0, y: 0, width: 200, height: 100), styleMask: [.titled, .closable], backing: .buffered, defer: false)
        other.isReleasedWhenClosed = false
        other.alphaValue = 0
        other.orderFront(nil)
        harness.controller.keyWindow = { other }
        harness.press("w")
        XCTAssertFalse(other.isVisible)
        XCTAssertTrue(harness.window.isVisible)
        XCTAssertEqual(commands(), "[]")
    }

    func testAConsoleWithoutTabsKeepsTheWindowsOwnHistoryAndCommands() {
        harness.html = { FakeConsole.html(title: $0.name) }
        harness.show()
        XCTAssertNil(page.tabs)
        for (key, modifiers) in [("t", NSEvent.ModifierFlags.command), ("\t", .control), ("3", .command)] {
            XCTAssertFalse(try XCTUnwrap(harness.item(for: key, modifiers)).isEnabled, key)
        }
        XCTAssertFalse(harness.titlebarButton(#selector(MainWindowController.showRecentPages(_:))).isEnabled)
        harness.press("w")
        XCTAssertFalse(harness.window.isVisible, "⌘W closes the window")
    }

    func testTheTabsComeBackWithTheAppAtTheTabInFront() throws {
        showTabs()
        report(#"{ current: "a", tabs: [{ id: "a", url: "/keys?q=1", title: "API keys", busy: true, entries: [{ url: "/keys?q=1", title: "API keys" }], index: 0 }, \#(Self.twoTabs).tabs[1]] }"#)
        let northwind = page.instance
        // The app quits: its window closes, and the next launch reads what it saved.
        harness.window.orderOut(nil)
        others.append(harness)

        harness = launch()
        let again = harness!
        let page = showTabs(in: again)
        let made = try XCTUnwrap(again.made.last)
        XCTAssertEqual(made.start, URL(string: "https://northwind.example.com/keys?q=1"))
        let saved = try XCTUnwrap(made.tabs.flatMap { try JSONSerialization.jsonObject(with: Data($0.utf8)) as? [String: Any] })
        XCTAssertEqual(saved["current"] as? String, "a")
        XCTAssertEqual((saved["tabs"] as? [[String: Any]])?.map { $0["url"] as? String }, ["/keys?q=1", "/limits"])
        XCTAssertEqual(page.tabs?.tabs.map(\.busy), [false, false], "nothing works on before the page is back")
        XCTAssertEqual(page.instance.id, northwind.id)
    }

    func testAnInstanceGoneTakesItsTabsWithIt() {
        showTabs()
        let id = page.instance.id
        XCTAssertNotNil(TabMemory(defaults: suite.defaults)[id])
        harness.store.remove(id)
        XCTAssertNil(TabMemory(defaults: suite.defaults)[id])
    }
}

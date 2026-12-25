import XCTest
@testable import Kaeso

@MainActor
final class WindowPageMemoryTests: XCTestCase {
    private let suite = DefaultsSuite()

    override func tearDown() {
        suite.remove()
        super.tearDown()
    }

    // A look an earlier version remembered says nothing about a rail.
    func testALookFromBeforeTheRailStillReads() throws {
        let saved = Data(#"{"console":true,"sidebarWidth":248,"collapsed":false,"panel":"rgb(0, 0, 0)","theme":"dark"}"#.utf8)
        let snapshot = try JSONDecoder().decode(PageSnapshot.self, from: saved)
        XCTAssertEqual(snapshot, PageSnapshot(console: true, sidebarWidth: 248, collapsed: false, rail: nil, panel: "rgb(0, 0, 0)", theme: "dark"))
        XCTAssertEqual(snapshot.knownRail, .absent, "the console it shows had none")
        let signedOut = try JSONDecoder().decode(PageSnapshot.self, from: Data(#"{"console":false,"sidebarWidth":0,"collapsed":false}"#.utf8))
        XCTAssertEqual(signedOut.knownRail, .unknown, "a sign-in page tells nothing about the console")
        let narrow = PageSnapshot(console: true, sidebarWidth: 0, collapsed: false, rail: .unknown)
        XCTAssertEqual(try JSONDecoder().decode(PageSnapshot.self, from: JSONEncoder().encode(narrow)).knownRail, .unknown, "nor does a console that showed no sidebar yet")
    }

    func testTheLastLookOfAnInstanceComesBack() {
        let id = UUID()
        let snapshot = PageSnapshot(console: true, sidebarWidth: 248, collapsed: false, panel: "rgb(255, 255, 255)", theme: "dark")
        PageMemory(defaults: suite.defaults).remember(snapshot, for: id)
        XCTAssertEqual(PageMemory(defaults: suite.defaults)[id], snapshot)
    }

    func testThePanelFollowsTheMacWhenItChangedBetweenLightAndDark() throws {
        func brightness(_ panel: String, in name: NSAppearance.Name) throws -> CGFloat {
            let color = try XCTUnwrap(PageSnapshot(console: true, sidebarWidth: 248, collapsed: false, panel: panel, theme: nil).panelColor)
            var shown: NSColor?
            try XCTUnwrap(NSAppearance(named: name)).performAsCurrentDrawingAppearance { shown = NSColor(cgColor: color.cgColor)?.usingColorSpace(.sRGB) }
            return try XCTUnwrap(shown).brightnessComponent
        }
        XCTAssertEqual(try brightness("rgb(16, 16, 16)", in: .darkAqua), 16 / 255, accuracy: 0.01)
        XCTAssertGreaterThan(try brightness("rgb(16, 16, 16)", in: .aqua), 0.9)
        XCTAssertEqual(try brightness("rgb(255, 255, 255)", in: .aqua), 1, accuracy: 0.01)
        XCTAssertLessThan(try brightness("rgb(255, 255, 255)", in: .darkAqua), 0.3)
    }

    func testInstancesRememberTheirOwnLook() {
        let memory = PageMemory(defaults: suite.defaults)
        let first = UUID()
        let second = UUID()
        memory.remember(PageSnapshot(console: true, sidebarWidth: 248, collapsed: false, panel: nil, theme: nil), for: first)
        memory.remember(PageSnapshot(console: false, sidebarWidth: 0, collapsed: false, panel: nil, theme: "light"), for: second)
        XCTAssertEqual(memory[first]?.console, true)
        XCTAssertEqual(memory[second]?.console, false)
        XCTAssertNil(memory[UUID()])
    }

    func testARemovedInstanceForgetsItsLook() {
        let memory = PageMemory(defaults: suite.defaults)
        let id = UUID()
        memory.remember(PageSnapshot(console: true, sidebarWidth: 248, collapsed: true, panel: nil, theme: nil), for: id)
        memory.forget(id)
        XCTAssertNil(memory[id])
    }

    func testUnreadableDataIsNoLook() {
        let id = UUID()
        suite.defaults.set(Data("not json".utf8), forKey: "page.\(id.uuidString)")
        XCTAssertNil(PageMemory(defaults: suite.defaults)[id])
    }

    func testTheTabsAnEarlierVersionKeptAreForgottenWhenTheWindowIsMade() {
        let kept = UUID()
        let defaults = suite.defaults
        let snapshot = PageSnapshot(console: true, sidebarWidth: 248, collapsed: false, panel: nil, theme: nil)
        PageMemory(defaults: defaults).remember(snapshot, for: kept)
        for id in [kept, UUID()] {
            defaults.set(Data(#"{"tabs":[{"url":"/requests?user=ada","title":"Requests"}]}"#.utf8), forKey: "tabs.\(id.uuidString)")
        }
        defaults.set("kept", forKey: "tabs.choice")

        let harness = WindowHarness(suite: suite)
        harness.window.orderOut(nil)

        XCTAssertEqual(defaults.dictionaryRepresentation().keys.filter { $0.hasPrefix("tabs.") }, ["tabs.choice"])
        XCTAssertEqual(PageMemory(defaults: defaults)[kept], snapshot)
    }
}

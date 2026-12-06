import XCTest
@testable import Kaeso

@MainActor
final class WindowPageMemoryTests: XCTestCase {
    private let suite = DefaultsSuite()

    override func tearDown() {
        suite.remove()
        super.tearDown()
    }

    func testTheLastLookOfAnInstanceComesBack() {
        let id = UUID()
        let snapshot = PageSnapshot(console: true, sidebarWidth: 248, collapsed: false, panel: "rgb(255, 255, 255)", theme: "dark")
        PageMemory(defaults: suite.defaults).remember(snapshot, for: id)
        XCTAssertEqual(PageMemory(defaults: suite.defaults)[id], snapshot)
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
}

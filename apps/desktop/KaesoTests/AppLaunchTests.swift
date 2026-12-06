import XCTest
@testable import Kaeso

// The app can start in the instance list, where no page has started WebKit yet. Tests run in the order of their names,
// so this one runs before any test that opens a page.
@MainActor
final class AppLaunchTests: XCTestCase {
    nonisolated private let suite = DefaultsSuite()

    nonisolated override func tearDown() {
        suite.remove()
        super.tearDown()
    }

    func testRemovingAnInstanceBeforeAnyPageOpenedForgetsItsData() async {
        let store = InstanceStore(defaults: suite.defaults)
        let instance = store.add(url: URL(string: "https://kaeso.example.com")!, name: "Northwind")
        store.remove(instance.id)
        await InstancePage.forgetData(of: instance.id).value
        XCTAssertNil(store[instance.id])
    }
}

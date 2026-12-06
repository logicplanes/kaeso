import XCTest
@testable import Kaeso

@MainActor
final class InstanceStoreTests: XCTestCase {
    nonisolated private let suite = DefaultsSuite()
    private let clock = SteppingClock()

    nonisolated override func tearDown() {
        suite.remove()
        super.tearDown()
    }

    private func makeStore() -> InstanceStore {
        InstanceStore(defaults: suite.defaults, now: clock.reading)
    }

    func testAnUnreadableEntryCostsOnlyItselfAndTheListAsItWasIsKept() throws {
        let kept = try saved(["Production": "https://kaeso.example.com"])
        var entries = try XCTUnwrap(JSONSerialization.jsonObject(with: kept) as? [Any])
        entries.insert(["id": "not a uuid", "name": 7], at: 0)
        let original = try JSONSerialization.data(withJSONObject: entries)
        suite.defaults.set(original, forKey: "instances")

        let store = makeStore()
        XCTAssertEqual(store.instances.map(\.name), ["Production"])
        store.add(url: url("https://staging.example.com"), name: "Staging")
        XCTAssertEqual(makeStore().instances.map(\.name), ["Production", "Staging"])
        XCTAssertEqual(suite.defaults.data(forKey: "instances.unreadable"), original)
    }

    func testAListThatIsNotAListAnyMoreIsKeptBeforeTheStoreStartsAfresh() {
        let original = Data("{\"broken\": true".utf8)
        suite.defaults.set(original, forKey: "instances")
        let store = makeStore()
        XCTAssertEqual(store.instances, [])
        store.add(url: url("https://kaeso.example.com"))
        XCTAssertEqual(suite.defaults.data(forKey: "instances.unreadable"), original)
    }

    func testAReadableListLeavesNothingAside() throws {
        _ = try saved(["Production": "https://kaeso.example.com"])
        XCTAssertEqual(makeStore().instances.map(\.name), ["Production"])
        XCTAssertNil(suite.defaults.data(forKey: "instances.unreadable"))
    }

    private func saved(_ instances: KeyValuePairs<String, String>) throws -> Data {
        let store = makeStore()
        for (name, address) in instances { store.add(url: url(address), name: name) }
        return try XCTUnwrap(suite.defaults.data(forKey: "instances"))
    }

    func testStartsEmptyAtTheSelector() {
        let store = makeStore()
        XCTAssertEqual(store.instances, [])
        XCTAssertEqual(store.location, .selector)
        XCTAssertNil(store.current)
    }

    func testAddSuggestsANameAndStampsTheTime() {
        let store = makeStore()
        let added = store.add(url: url("https://ai.acme.co.uk"))
        XCTAssertEqual(added.name, "Acme")
        XCTAssertEqual(added.url, url("https://ai.acme.co.uk"))
        XCTAssertEqual(added.addedAt, clock.now)
        XCTAssertNil(added.lastOpenedAt)
        XCTAssertEqual(store.instances, [added])
    }

    func testAddKeepsAGivenNameWithoutItsSpaces() {
        let store = makeStore()
        XCTAssertEqual(store.add(url: url("https://kaeso.example.com"), name: "  Production \n").name, "Production")
        XCTAssertEqual(store.add(url: url("https://kaeso.example.org"), name: "   ").name, "Example")
    }

    func testAddingAKnownAddressReturnsTheInstanceThatHasIt() {
        let store = makeStore()
        let first = store.add(url: url("https://kaeso.example.com"), name: "Production")
        clock.advance(by: 60)
        let again = store.add(url: url("https://kaeso.example.com:443/console/keys"), name: "Other")
        XCTAssertEqual(again, first)
        XCTAssertEqual(store.instances.map(\.name), ["Production"])
    }

    func testTheSameHostOnAnotherPortOrSchemeIsAnotherInstance() {
        let store = makeStore()
        store.add(url: url("http://localhost:3000"))
        store.add(url: url("http://localhost:3001"))
        store.add(url: url("https://localhost:3000"))
        XCTAssertEqual(store.instances.count, 3)
    }

    func testInstancesKeepTheOrderTheyWereAddedIn() {
        let store = makeStore()
        let names = ["Acme", "Northwind", "Contoso"]
        for name in names { store.add(url: url("https://kaeso.\(name.lowercased()).example"), name: name) }
        XCTAssertEqual(store.instances.map(\.name), names)
        XCTAssertEqual(makeStore().instances.map(\.name), names)
    }

    func testRenameSavesATrimmedName() {
        let store = makeStore()
        let instance = store.add(url: url("https://kaeso.example.com"))
        store.rename(instance.id, to: "  Staging  ")
        XCTAssertEqual(store[instance.id]?.name, "Staging")
        XCTAssertEqual(makeStore()[instance.id]?.name, "Staging")
    }

    func testRenameToBlankKeepsTheName() {
        let store = makeStore()
        let instance = store.add(url: url("https://kaeso.example.com"), name: "Production")
        store.rename(instance.id, to: "   ")
        store.rename(instance.id, to: "")
        XCTAssertEqual(store[instance.id]?.name, "Production")
    }

    func testRenameOfAnUnknownInstanceChangesNothing() {
        let store = makeStore()
        let instance = store.add(url: url("https://kaeso.example.com"), name: "Production")
        store.rename(UUID(), to: "Other")
        XCTAssertEqual(store.instances, [instance])
    }

    func testRemoveKeepsTheOthersInOrder() {
        let store = makeStore()
        let a = store.add(url: url("https://a.example.com"), name: "A")
        let b = store.add(url: url("https://b.example.com"), name: "B")
        let c = store.add(url: url("https://c.example.com"), name: "C")
        store.remove(b.id)
        XCTAssertEqual(store.instances, [a, c])
        XCTAssertNil(store[b.id])
        XCTAssertNil(store.instance(for: url("https://b.example.com")))
        XCTAssertEqual(makeStore().instances, [a, c])
    }

    func testRemovingTheOpenInstanceGoesBackToTheSelector() {
        let store = makeStore()
        let a = store.add(url: url("https://a.example.com"))
        let b = store.add(url: url("https://b.example.com"))
        store.open(a.id)
        store.remove(b.id)
        XCTAssertEqual(store.location, .instance(a.id))
        store.remove(a.id)
        XCTAssertEqual(store.location, .selector)
        XCTAssertEqual(makeStore().location, .selector)
    }

    func testMoveReordersAndSaves() {
        let store = makeStore()
        for name in ["A", "B", "C"] { store.add(url: url("https://\(name.lowercased()).example.com"), name: name) }
        store.move(from: IndexSet(integer: 0), to: 3)
        XCTAssertEqual(store.instances.map(\.name), ["B", "C", "A"])
        store.move(from: IndexSet(integer: 2), to: 0)
        XCTAssertEqual(store.instances.map(\.name), ["A", "B", "C"])
        store.move(from: IndexSet([0, 1]), to: 3)
        XCTAssertEqual(makeStore().instances.map(\.name), ["C", "A", "B"])
    }

    func testOpenStampsTheTimeAndRemembersTheLocation() {
        let store = makeStore()
        let a = store.add(url: url("https://a.example.com"))
        let b = store.add(url: url("https://b.example.com"))
        clock.advance(by: 90)
        store.open(b.id)
        XCTAssertEqual(store.location, .instance(b.id))
        XCTAssertEqual(store.current?.id, b.id)
        XCTAssertEqual(store[b.id]?.lastOpenedAt, clock.now)
        XCTAssertNil(store[a.id]?.lastOpenedAt)

        let relaunched = makeStore()
        XCTAssertEqual(relaunched.location, .instance(b.id))
        XCTAssertEqual(relaunched.current, store.current)
        XCTAssertEqual(relaunched.instances, store.instances)
    }

    func testOpeningAgainMovesTheTimeOn() {
        let store = makeStore()
        let a = store.add(url: url("https://a.example.com"))
        store.open(a.id)
        let first = clock.now
        clock.advance(by: 3600)
        store.open(a.id)
        XCTAssertEqual(store[a.id]?.lastOpenedAt, clock.now)
        XCTAssertNotEqual(store[a.id]?.lastOpenedAt, first)
    }

    func testOpenOfAnUnknownInstanceChangesNothing() {
        let store = makeStore()
        store.add(url: url("https://a.example.com"))
        store.open(UUID())
        XCTAssertEqual(store.location, .selector)
        XCTAssertNil(store.instances[0].lastOpenedAt)
    }

    func testShowSelectorForgetsTheLocation() {
        let store = makeStore()
        let a = store.add(url: url("https://a.example.com"))
        store.open(a.id)
        store.showSelector()
        XCTAssertEqual(store.location, .selector)
        XCTAssertNil(store.current)
        XCTAssertNil(suite.defaults.string(forKey: "location"))
        XCTAssertEqual(makeStore().location, .selector)
    }

    func testASavedLocationWithoutItsInstanceOpensTheSelector() {
        let store = makeStore()
        store.add(url: url("https://a.example.com"))
        suite.defaults.set(UUID().uuidString, forKey: "location")
        XCTAssertEqual(makeStore().location, .selector)
        suite.defaults.set("not a uuid", forKey: "location")
        XCTAssertEqual(makeStore().location, .selector)
    }

    func testAnUnreadableListStartsEmpty() {
        suite.defaults.set(Data("not json".utf8), forKey: "instances")
        suite.defaults.set(UUID().uuidString, forKey: "location")
        let store = makeStore()
        XCTAssertEqual(store.instances, [])
        XCTAssertEqual(store.location, .selector)
    }

    func testInstanceForAnAddressMatchesItsOrigin() {
        let store = makeStore()
        let a = store.add(url: url("https://kaeso.example.com"))
        XCTAssertEqual(store.instance(for: url("https://kaeso.example.com/console/requests")), a)
        XCTAssertEqual(store.instance(for: url("https://KAESO.example.com:443")), a)
        XCTAssertNil(store.instance(for: url("http://kaeso.example.com")))
        XCTAssertNil(store.instance(for: url("https://sso.example.com")))
    }
}

final class InstanceTests: XCTestCase {
    private func instance(_ name: String, _ address: String) -> Instance {
        Instance(id: UUID(), name: name, url: url(address), addedAt: Date(timeIntervalSinceReferenceDate: 0), lastOpenedAt: nil)
    }

    func testDetailIsTheHostWhenTheNameSaysSomethingElse() {
        XCTAssertEqual(instance("Production", "https://kaeso.example.com").detail, "kaeso.example.com")
        XCTAssertEqual(instance("Local", "http://localhost:3000").detail, "localhost:3000")
    }

    func testDetailIsEmptyWhenTheNameIsTheHost() {
        XCTAssertNil(instance("kaeso.example.com", "https://kaeso.example.com").detail)
        XCTAssertNil(instance("Kaeso.Example.COM", "https://kaeso.example.com").detail)
        XCTAssertNil(instance("localhost:3000", "http://localhost:3000").detail)
    }

    func testHostIsTheLabel() {
        XCTAssertEqual(instance("A", "https://kaeso.example.com:8443").host, "kaeso.example.com:8443")
    }

    func testOwnsPagesOfItsOriginOnly() {
        let production = instance("Production", "https://kaeso.example.com")
        XCTAssertTrue(production.owns(url("https://kaeso.example.com/sign-in?next=/keys")))
        XCTAssertFalse(production.owns(url("https://sso.example.com/authorize")))
        XCTAssertFalse(production.owns(url("http://kaeso.example.com")))
    }
}

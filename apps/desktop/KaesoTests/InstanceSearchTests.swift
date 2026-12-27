import AppKit
import XCTest
@testable import Kaeso

@MainActor
final class InstanceSearchTests: XCTestCase {
    nonisolated private let suite = DefaultsSuite()
    private let clock = SteppingClock()
    private var opened: [UUID] = []

    nonisolated override func tearDown() {
        suite.remove()
        super.tearDown()
    }

    private func makeModel(_ addresses: [(String, String)] = []) -> (SelectorModel, InstanceStore) {
        let store = InstanceStore(defaults: suite.defaults, now: clock.reading)
        for (name, address) in addresses { store.add(url: url(address), name: name) }
        let model = SelectorModel(store: store, locals: LocalInstances(store: store, host: LocalHost(commands: NoCommands())))
        model.open = { [weak self] id in self?.opened.append(id) }
        model.probe = InstanceProbe(session: ProbeURLProtocol.session(), timeout: 5)
        return (model, store)
    }

    private func threeInstances() -> (SelectorModel, InstanceStore) {
        makeModel([("Acme", "https://ai.acme.com"), ("Northwind", "https://kaeso.northwind.example"), ("Contoso", "http://localhost:3000")])
    }

    private func names(_ rows: [SelectorModel.Row]) -> [String] {
        rows.map { row in
            switch row {
            case .instance(let instance): instance.name
            case .add(let url): "add \(url.absoluteString)"
            case .demo: "demo"
            case .settingUp, .runHere, .connect: row.id
            }
        }
    }

    func testWithoutInstancesTheListOffersToRunOneHereOrToConnect() {
        let (model, _) = makeModel()
        model.prepare(returnTo: nil)
        XCTAssertEqual(model.rows, [.runHere, .connect])
        XCTAssertEqual(model.selection, "run-here")
        XCTAssertTrue(model.showsDemoLink)
        var setsUp = 0
        model.setUpHere = { setsUp += 1 }
        model.activateSelection()
        XCTAssertEqual(setsUp, 1)
    }

    func testConnectingOffersTheDemoAndEscapeGoesBackToTheChoice() {
        let (model, _) = makeModel()
        model.prepare(returnTo: nil)
        model.move(1)
        model.activateSelection()
        XCTAssertFalse(model.asksHowToBegin)
        XCTAssertEqual(model.rows, [.demo])
        model.query = "kaeso.example.com"
        XCTAssertTrue(model.cancel())
        XCTAssertFalse(model.asksHowToBegin)
        XCTAssertTrue(model.cancel())
        XCTAssertTrue(model.asksHowToBegin)
        XCTAssertEqual(model.selection, "connect")
        XCTAssertFalse(model.cancel())
        model.activate(.connect)
        XCTAssertEqual(model.selection, "demo")
        XCTAssertEqual(model.returnHint, "Open the demo")
        XCTAssertFalse(model.showsDemoLink)
    }

    func testInstancesAreListedInTheirOrder() {
        let (model, store) = threeInstances()
        XCTAssertEqual(model.rows, store.instances.map(SelectorModel.Row.instance))
        XCTAssertEqual(names(model.rows), ["Acme", "Northwind", "Contoso"])
        XCTAssertTrue(model.showsDemoLink)
    }

    func testABlankQueryListsEverything() {
        let (model, _) = threeInstances()
        model.query = "   "
        XCTAssertEqual(names(model.rows), ["Acme", "Northwind", "Contoso"])
    }

    func testTheQueryMatchesNamesAndHosts() {
        let (model, _) = threeInstances()
        model.query = "north"
        XCTAssertEqual(names(model.rows), ["Northwind"])
        model.query = "LOCALHOST"
        XCTAssertEqual(names(model.rows), ["Contoso"])
        model.query = "n"
        XCTAssertEqual(names(model.rows), ["Northwind", "Contoso"])
    }

    func testAKnownAddressShowsItsInstanceWithoutAnAddRow() {
        let (model, _) = threeInstances()
        model.query = "ai.acme.com"
        XCTAssertEqual(names(model.rows), ["Acme"])
        model.query = "localhost:3000"
        XCTAssertEqual(names(model.rows), ["Contoso"])
    }

    func testAPastedLinkIntoAKnownInstanceShowsThatInstance() {
        let (model, _) = threeInstances()
        model.query = "https://ai.acme.com/orgs/acme/projects/search"
        XCTAssertEqual(names(model.rows), ["Acme"])
        XCTAssertEqual(model.selection, model.rows.first?.id)
        model.query = "http://localhost:3000/settings/account"
        XCTAssertEqual(names(model.rows), ["Contoso"])
    }

    func testANewAddressGetsAnAddRow() {
        let (model, _) = threeInstances()
        model.query = "kaeso.example.org"
        XCTAssertEqual(model.rows, [.add(url("https://kaeso.example.org"))])
        XCTAssertEqual(model.selection, "add")
        model.query = "localhost:3001"
        XCTAssertEqual(model.rows, [.add(url("http://localhost:3001"))])
    }

    func testAnAddressThatAlsoMatchesKeepsBoth() {
        let (model, _) = threeInstances()
        model.query = "acme.com"
        XCTAssertEqual(names(model.rows), ["Acme", "add https://acme.com"])
        XCTAssertEqual(model.selection, model.rows.first?.id)
    }

    func testAWordThatMatchesOffersNoAddRow() {
        let (model, _) = threeInstances()
        model.query = "acme"
        XCTAssertEqual(names(model.rows), ["Acme"])
    }

    func testAWordThatMatchesNothingIsOfferedAsAHostOnTheNetwork() {
        let (model, _) = threeInstances()
        model.query = "nas"
        XCTAssertEqual(model.rows, [.add(url("http://nas"))])
    }

    func testAnInsecureOrInvalidAddressOffersNothing() {
        let (model, _) = threeInstances()
        model.query = "http://kaeso.example.org"
        XCTAssertEqual(model.rows, [])
        XCTAssertNil(model.selection)
        model.query = "ftp://kaeso.example.org"
        XCTAssertEqual(model.rows, [])
    }

    func testAnAddressThatCantBeAddedSaysWhy() {
        let (model, _) = threeInstances()
        model.query = "http://kaeso.example.org"
        XCTAssertEqual(model.addressNote, String(localized: "Addresses on the internet need https://."))
        model.query = "ftp://kaeso.example.org"
        XCTAssertEqual(model.addressNote, String(localized: "Enter a web address, such as kaeso.example.com."))
        model.query = "kaeso.example.org:99999"
        XCTAssertEqual(model.addressNote, String(localized: "Enter a web address, such as kaeso.example.com."))
        for fine in ["kaeso.example.org", "http://nas.local:8080", "Northwind", "nothing like it"] {
            model.query = fine
            XCTAssertNil(model.addressNote, fine)
        }
    }

    func testTypingSelectsTheFirstRow() {
        let (model, store) = threeInstances()
        model.selection = store.instances[2].id.uuidString
        model.query = "n"
        XCTAssertEqual(model.selection, model.rows.first?.id)
        XCTAssertEqual(names(model.rows).first, "Northwind")
    }

    func testMoveStepsThroughTheRowsAndStopsAtTheEnds() {
        let (model, store) = threeInstances()
        let ids = store.instances.map(\.id.uuidString)
        model.selection = ids[0]
        model.move(1)
        XCTAssertEqual(model.selection, ids[1])
        model.move(1)
        XCTAssertEqual(model.selection, ids[2])
        model.move(1)
        XCTAssertEqual(model.selection, ids[2])
        model.move(-1)
        XCTAssertEqual(model.selection, ids[1])
        model.move(-5)
        XCTAssertEqual(model.selection, ids[0])
        model.move(-1)
        XCTAssertEqual(model.selection, ids[0])
    }

    func testMoveWithoutASelectionStartsAtTheNearEnd() {
        let (model, store) = threeInstances()
        model.selection = nil
        model.move(1)
        XCTAssertEqual(model.selection, store.instances[0].id.uuidString)
        model.selection = "gone"
        model.move(-1)
        XCTAssertEqual(model.selection, store.instances[2].id.uuidString)
    }

    func testMoveWithoutRowsDoesNothing() {
        let (model, _) = threeInstances()
        model.query = "http://kaeso.example.org"
        model.move(1)
        model.move(-1)
        XCTAssertNil(model.selection)
    }

    func testPrepareSelectsTheInstanceToReturnTo() {
        let (model, store) = threeInstances()
        model.query = "north"
        model.prepare(returnTo: store.instances[2].id)
        XCTAssertEqual(model.query, "")
        XCTAssertEqual(model.returnTo, store.instances[2].id)
        XCTAssertEqual(model.selection, store.instances[2].id.uuidString)
    }

    func testPrepareWithoutAnInstanceSelectsTheLastOneOpened() {
        let (model, store) = threeInstances()
        model.prepare(returnTo: nil)
        XCTAssertEqual(model.selection, store.instances[0].id.uuidString)

        store.open(store.instances[2].id)
        clock.advance(by: 60)
        store.open(store.instances[1].id)
        model.prepare(returnTo: nil)
        XCTAssertNil(model.returnTo)
        XCTAssertEqual(model.selection, store.instances[1].id.uuidString)

        model.prepare(returnTo: UUID())
        XCTAssertNil(model.returnTo)
        XCTAssertEqual(model.selection, store.instances[1].id.uuidString)
    }

    func testActivatingAnInstanceOpensIt() {
        let (model, store) = threeInstances()
        model.activate(.instance(store.instances[1]))
        model.selection = store.instances[2].id.uuidString
        model.activateSelection()
        model.selection = nil
        model.activateSelection()
        XCTAssertEqual(opened, [store.instances[1].id, store.instances[2].id, store.instances[0].id])
    }

    func testOpenAtAnIndex() {
        let (model, store) = threeInstances()
        model.open(at: 1)
        model.open(at: 3)
        model.open(at: -1)
        XCTAssertEqual(opened, [store.instances[1].id])
    }

    func testTheDemoIsAddedOnceAndOpened() {
        let (model, store) = makeModel()
        model.activate(.demo)
        model.openDemo()
        XCTAssertEqual(store.instances.count, 1)
        let demo = store.instances[0]
        XCTAssertEqual(demo.name, "Kaeso demo")
        XCTAssertEqual(demo.url, SelectorModel.demo)
        XCTAssertEqual(opened, [demo.id, demo.id])
        XCTAssertFalse(model.showsDemoLink)
    }

    func testTheDemoLinkShowsWhileTheDemoIsNotInTheList() {
        let (model, store) = threeInstances()
        XCTAssertTrue(model.showsDemoLink)
        store.add(url: url("https://demo.kaeso.app/console"))
        XCTAssertFalse(model.showsDemoLink)
    }

    func testAddAnywayAddsTheTypedAddressAndOpensIt() {
        let (model, store) = threeInstances()
        model.query = "kaeso.example.org"
        model.addAnyway()
        let added = store.instances.last
        XCTAssertEqual(added?.url, url("https://kaeso.example.org"))
        XCTAssertEqual(added?.name, "Example")
        XCTAssertEqual(model.query, "")
        XCTAssertEqual(opened, [added?.id].compactMap { $0 })
    }

    func testAddAnywayWithoutAnAddressDoesNothing() {
        let (model, store) = threeInstances()
        model.query = "acme"
        model.addAnyway()
        XCTAssertEqual(store.instances.count, 3)
        XCTAssertEqual(opened, [])
    }

    func testAKaesoInstallIsAddedAndOpened() async throws {
        let (model, store) = threeInstances()
        ProbeURLProtocol.answer(with: .status(200, #"{"password":true,"magic_link":false}"#))
        await model.verify(url("https://kaeso.example.org"))
        XCTAssertNil(model.problem)
        XCTAssertNil(model.checking)
        let added = try XCTUnwrap(store.instance(for: url("https://kaeso.example.org")))
        XCTAssertEqual(opened, [added.id])
        let request = try XCTUnwrap(ProbeURLProtocol.requests.first)
        XCTAssertEqual(request.url?.absoluteString, "https://kaeso.example.org/platform/v1/auth/methods")
        XCTAssertEqual(request.value(forHTTPHeaderField: "Accept"), "application/json")
    }

    func testAnotherServerIsNotAdded() async {
        let (model, store) = threeInstances()
        ProbeURLProtocol.answer(with: .status(404, "Not Found"))
        await model.verify(url("https://kaeso.example.org"))
        XCTAssertEqual(model.problem, .notKaeso)
        XCTAssertEqual(model.problemTitle, "No Kaeso install answers at this address.")
        XCTAssertEqual(model.problemDetail, "Check the address, or add it anyway.")
        XCTAssertEqual(model.problemIcon, .help16)
        XCTAssertEqual(store.instances.count, 3)
        XCTAssertEqual(opened, [])
    }

    func testAPageThatIsNotTheSignInMethodsIsNotKaeso() async {
        let (model, _) = threeInstances()
        ProbeURLProtocol.answer(with: .status(200, "<!doctype html><title>Welcome</title>"))
        await model.verify(url("https://kaeso.example.org"))
        XCTAssertEqual(model.problem, .notKaeso)
    }

    func testAnUnreachableAddressSaysWhy() async throws {
        let (model, store) = threeInstances()
        ProbeURLProtocol.answer(with: .failure(.cannotFindHost))
        await model.verify(url("https://kaeso.example.org"))
        XCTAssertEqual(model.problemTitle, "Can’t reach this address.")
        let reason = try XCTUnwrap(model.problemDetail)
        XCTAssertEqual(model.problemIcon, .warning16)
        XCTAssertEqual(model.problem, .unreachable(reason))
        XCTAssertFalse(reason.isEmpty)
        XCTAssertEqual(store.instances.count, 3)
    }

    func testReturnSaysWhatItDoesAndOffersToTryAgainAfterAFailedCheck() async {
        let (model, _) = threeInstances()
        XCTAssertEqual(model.returnHint, "Open")
        model.query = "kaeso.example.org"
        XCTAssertEqual(model.returnHint, "Add")
        ProbeURLProtocol.answer(with: .status(404, ""))
        await model.verify(url("https://kaeso.example.org"))
        XCTAssertEqual(model.returnHint, "Try Again")
    }

    func testTypingClearsTheProblem() async {
        let (model, _) = threeInstances()
        model.query = "kaeso.example.org"
        ProbeURLProtocol.answer(with: .status(404, ""))
        await model.verify(url("https://kaeso.example.org"))
        XCTAssertNotNil(model.problemTitle)
        model.query = "kaeso.example.net"
        XCTAssertNil(model.problem)
        XCTAssertNil(model.problemTitle)
    }

    func testAddAnywayAfterAProblemAddsTheAddress() async {
        let (model, store) = threeInstances()
        model.query = "kaeso.example.org"
        ProbeURLProtocol.answer(with: .status(503, ""))
        await model.verify(url("https://kaeso.example.org"))
        model.addAnyway()
        XCTAssertNotNil(store.instance(for: url("https://kaeso.example.org")))
        XCTAssertEqual(opened.count, 1)
    }

    func testEscapeClearsTheTextBeforeItCloses() {
        let (model, _) = threeInstances()
        model.query = "north"
        XCTAssertTrue(model.cancel())
        XCTAssertEqual(model.query, "")
        XCTAssertFalse(model.cancel())
    }

    func testOnlyAPointerThatMovedTakesTheSelection() {
        let (model, store) = threeInstances()
        var pointer = NSPoint(x: 100, y: 100)
        model.pointerLocation = { pointer }
        let rows = model.rows
        model.prepare(returnTo: store.instances[0].id)
        model.point(at: rows[2])
        XCTAssertEqual(model.selection, rows[0].id)

        pointer = NSPoint(x: 100, y: 140)
        model.point(at: rows[2])
        XCTAssertEqual(model.selection, rows[2].id)
        model.point(at: rows[1])
        XCTAssertEqual(model.selection, rows[2].id)

        model.move(-2)
        XCTAssertEqual(model.selection, rows[0].id)
        model.point(at: rows[1])
        XCTAssertEqual(model.selection, rows[0].id)
    }

    func testSelectedRowFollowsTheSelection() {
        let (model, store) = threeInstances()
        model.selection = store.instances[1].id.uuidString
        XCTAssertEqual(model.selectedRow, .instance(store.instances[1]))
        model.selection = "gone"
        XCTAssertNil(model.selectedRow)
    }

    func testRemovingTheSelectedInstanceSelectsTheFirstRow() {
        let (model, store) = threeInstances()
        let current = store.instances[1]
        model.prepare(returnTo: current.id)
        model.remove(current)
        XCTAssertNil(model.returnTo)
        XCTAssertNil(store[current.id])
        XCTAssertEqual(model.selection, store.instances[0].id.uuidString)
        XCTAssertEqual(names(model.rows), ["Acme", "Contoso"])
    }

    func testRemovingTheLastInstanceLeavesTheTwoWaysToBegin() {
        let (model, store) = makeModel([("Acme", "https://ai.acme.com")])
        model.prepare(returnTo: nil)
        model.remove(store.instances[0])
        XCTAssertEqual(model.rows, [.runHere, .connect])
        XCTAssertEqual(model.selection, "run-here")
    }
}

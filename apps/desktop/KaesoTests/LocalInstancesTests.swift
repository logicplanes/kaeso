import AppKit
import XCTest
@testable import Kaeso

@MainActor
final class LocalInstancesTests: XCTestCase {
    private let suite = DefaultsSuite()
    private let directed = DirectedCommands()
    private var store: InstanceStore!
    private var locals: LocalInstances!
    private var places: [LocalInstances.Place] = []
    private var shown: UUID?
    private var showsSetup = false
    private var forgotten: [String] = []

    override func setUp() async throws {
        store = InstanceStore(defaults: suite.defaults)
        locals = LocalInstances(store: store, host: LocalHost(commands: directed.commands, pause: { throw CancellationError() }))
        locals.show = { [unowned self] in places.append($0) }
        locals.shown = { [unowned self] in shown }
        locals.showsSetup = { [unowned self] in showsSetup }
        locals.forget = { [unowned self] in forgotten.append($0.name) }
    }

    override func tearDown() async throws { suite.remove() }

    private func until(_ what: String, _ condition: () -> Bool) async {
        for _ in 0..<10_000 where !condition() { await Task.yield() }
        XCTAssertTrue(condition(), what)
    }

    private func found(_ installs: (name: String, state: String, port: Int, update: String?)...) async {
        directed.installs = installs
        await locals.host.look()
    }

    private func asked(_ request: HelperRequest) async {
        await until("\(request) in \(directed.requests)") { directed.requests.contains(request) }
    }

    func testAnInstallFromTheTerminalIsFoundAndKeepsItsPlace() async {
        await found(("local", "running", 8080, nil), ("work", "stopped", 8081, nil))
        XCTAssertEqual(store.instances.map(\.name), ["Local", "Work"])
        XCTAssertEqual(store.instances.map(\.url.absoluteString), ["http://localhost:8080", "http://localhost:8081"])
        let ids = store.instances.map(\.id)
        await found(("local", "running", 9090, nil), ("work", "stopped", 8081, nil))
        XCTAssertEqual(store.instances.map(\.id), ids)
        XCTAssertEqual(store.instances[0].url.absoluteString, "http://localhost:9090")
    }

    func testAnAddressAddedByHandBecomesTheInstallItBelongsTo() async {
        let mine = store.add(url: URL(string: "http://localhost:8080")!, name: "Mine")
        await found(("local", "running", 8080, nil))
        XCTAssertEqual(store.instances.map(\.id), [mine.id])
        XCTAssertEqual(store.instances[0].install, .usual)
    }

    func testAnInstallDeletedInTheTerminalIsAnAddressAgain() async {
        await found(("local", "running", 8080, nil))
        await found()
        XCTAssertEqual(store.instances.map(\.install), [nil])
        XCTAssertEqual(locals.commands(for: store.instances[0]), [])
    }

    func testChoosingAStoppedOneStartsItAndThenOpensIt() async {
        await found(("local", "stopped", 8080, nil))
        let id = store.instances[0].id
        XCTAssertEqual(locals.place(for: id, starting: false), .install(id))
        XCTAssertEqual(locals.status(of: .usual), LocalStatus(mark: .stopped, text: "Stopped"))
        XCTAssertFalse(directed.requests.contains(.up(.usual, port: nil)))

        XCTAssertEqual(locals.place(for: id, starting: true), .install(id))
        shown = id
        XCTAssertEqual(locals.status(of: .usual), LocalStatus(mark: .busy, text: "Starting…"))
        await asked(.up(.usual, port: nil))
        directed.installs = [("local", "running", 8080, nil)]
        directed.say("second-start")
        await until("the console opens") { places.last == .console(id, nil) }
        XCTAssertEqual(locals.status(of: .usual), LocalStatus(mark: .running, text: "Running"))
        XCTAssertEqual(locals.place(for: id, starting: true), .console(id, nil))
    }

    func testOneStartedInTheTerminalOpensWhereItSaidThatItIsStopped() async {
        var halted: UUID?
        locals.halted = { halted }
        await found(("local", "stopped", 8080, nil), ("work", "stopped", 8081, nil))
        halted = store.instances[0].id
        await found(("local", "stopped", 8080, nil), ("work", "running", 8081, nil))
        XCTAssertEqual(places, [])
        await found(("local", "running", 8080, nil), ("work", "running", 8081, nil))
        XCTAssertEqual(places, [.console(store.instances[0].id, nil)])
    }

    func testItsPageNeverSaysStoppedWhileTheConsoleLoads() async {
        await found(("local", "stopped", 8080, nil))
        let stage = { [unowned self] in InstallPage.Stage(of: .usual, in: locals.host) }
        XCTAssertEqual(stage(), .stopped)
        locals.host.start(.usual)
        XCTAssertEqual(stage(), .working)
        await asked(.up(.usual, port: nil))
        directed.installs = [("local", "running", 8080, nil)]
        directed.say("second-start")
        await until("the start ends") { locals.host.works.isEmpty }
        XCTAssertEqual(stage(), .opening)
        locals.host.stop(.usual)
        await asked(.down(.usual))
        directed.say("did-not-start")
        await until("the stop fails") { locals.host.works.isEmpty }
        XCTAssertEqual(stage(), .failed)
    }

    func testOneThatFinishesElsewhereDoesNotTakeTheWindow() async {
        await found(("local", "stopped", 8080, nil))
        shown = store.add(url: URL(string: "https://kaeso.example.com")!).id
        locals.host.start(.usual)
        await asked(.up(.usual, port: nil))
        directed.installs = [("local", "running", 8080, nil)]
        directed.say("second-start")
        await until("the start ends") { locals.host.works.isEmpty }
        XCTAssertEqual(places, [])
    }

    func testAFailureIsShownAlthoughDockerHangs() async throws {
        let gate = AsyncStream.makeStream(of: Void.self)
        let host = LocalHost(commands: directed.commands, patience: { _ in for await _ in gate.stream { break } })
        host.start(.usual)
        await asked(.up(.usual, port: nil))
        directed.hangs = true
        directed.say("did-not-start")
        await until("the list is asked for") { directed.requests.contains(.list) }
        XCTAssertNotNil(host.works[.usual])
        gate.continuation.yield()
        await until("the failure") { host.works[.usual] == nil }
        XCTAssertNotNil(host.troubles[.usual])
    }

    func testASetupTriedAgainOpensWhereItIsWatched() async throws {
        await found(("local", "stopped", 8080, nil))
        let id = store.instances[0].id
        shown = id
        locals.host.setUp(.usual, port: nil)
        await asked(.up(.usual, port: nil))
        directed.installs = [("local", "running", 8080, nil)]
        directed.say("start-without-account")
        await until("the console opens") { !places.isEmpty }
        guard case .console(id, .some) = places.last else { return XCTFail("\(places)") }
    }

    func testANewOneOpensItsSetupLinkOnce() async throws {
        await locals.setup.prepare()
        showsSetup = true
        locals.setup.setUp()
        await asked(.up(.usual, port: .first))
        XCTAssertEqual(store.instances, [])
        directed.installs = [("local", "running", 8080, nil)]
        directed.say("first-install")
        await until("the console opens") { !places.isEmpty }
        let id = try XCTUnwrap(store.instances.first?.id)
        guard case .console(id, let link?) = places[0] else { return XCTFail("\(places)") }
        XCTAssertEqual(link.url.path(), "/setup")
        XCTAssertEqual(locals.setup.stage, .finished)
        XCTAssertEqual(locals.place(for: id, starting: true), .console(id, nil))
    }

    func testTheAppKeepsNoSetupLinkAndAsksAgainWhereAPageNeedsOne() async throws {
        await locals.setup.prepare()
        locals.setup.setUp()
        await asked(.up(.usual, port: .first))
        directed.installs = [("local", "running", 8080, nil)]
        directed.say("first-install")
        await until("the setup ends") { !store.instances.isEmpty && locals.host.works.isEmpty }
        XCTAssertEqual(places, [])
        let id = store.instances[0].id
        XCTAssertEqual(locals.place(for: id, starting: true), .console(id, nil))

        shown = id
        locals.needsSetupLink(id)
        await asked(.up(.usual, port: nil))
        XCTAssertEqual(places, [.install(id)])
        directed.say("start-without-account")
        await until("the console opens") { places.count == 2 }
        guard case .console(id, .some) = places[1] else { return XCTFail("\(places)") }

        locals.needsSetupLink(id)
        await until("it asks again") { directed.requests.count { $0 == .up(.usual, port: nil) } == 2 }
        directed.say("second-start")
        await until("it opens without one") { places.last == .console(id, nil) }
        let asked = directed.requests.count
        locals.needsSetupLink(id)
        XCTAssertTrue(locals.host.works.isEmpty)
        XCTAssertEqual(directed.requests.count, asked)
        for (key, value) in suite.defaults.dictionaryRepresentation() {
            let kept = (value as? Data).map { String(decoding: $0, as: UTF8.self) } ?? "\(value)"
            XCTAssertFalse(kept.contains("token="), key)
        }
    }

    func testAFailedUpdateOffersTheWayBack() async {
        await found(("local", "running", 8080, "2.0.0"))
        let id = store.instances[0].id
        shown = id
        XCTAssertEqual(locals.status(of: .usual).text, "Running, update available")
        locals.perform(.update("2.0.0"), on: store.instances[0])
        await asked(.update(.usual, stepsByHandDone: false))
        XCTAssertEqual(places, [.install(id)])
        directed.say("steps-by-hand")
        await until("the update stops") { locals.host.troubles[.usual] != nil }
        XCTAssertEqual(locals.place(for: id, starting: true), .install(id))
        locals.host.forgetTrouble(of: .usual)
        XCTAssertEqual(locals.place(for: id, starting: true), .console(id, nil))
    }

    func testTheMenuOffersOnlyWhatWorksNow() async {
        await found(("local", "running", 8080, "1.4.0"), ("work", "stopped", 8081, nil))
        let looks: [LocalCommand] = [.showLogs, .copyAPIAddress, .showInFinder]
        XCTAssertEqual(locals.commands(for: store.instances[0]), [[.stop, .restart], [.update("1.4.0"), .whatsNew("1.4.0"), .updateAutomatically], looks, [.delete]])
        XCTAssertEqual(locals.commands(for: store.instances[1]), [[.start], [.updateAutomatically], looks, [.delete]])
        XCTAssertEqual(looks.map { locals.isOn($0, for: store.instances[0]) }, [nil, nil, nil])
        XCTAssertEqual(locals.isOn(.updateAutomatically, for: store.instances[0]), false)
        locals.perform(.updateAutomatically, on: store.instances[0])
        XCTAssertEqual(store.instances.map { locals.isOn(.updateAutomatically, for: $0) }, [true, false])
        locals.host.stop(.usual)
        XCTAssertEqual(locals.commands(for: store.instances[0]), [looks])
        XCTAssertEqual(locals.commands(for: store.add(url: URL(string: "https://kaeso.example.com")!)), [])
    }

    func testServersOnThisMacAreAllowedAfterAQuestionAndNoLongerAtOnce() async throws {
        var agree: (() -> Void)?
        var restarts: [Bool] = []
        locals.confirmServers = {
            restarts.append($1)
            agree = $2
        }
        directed.servers = ["local": "off"]
        await found(("local", "running", 8080, nil))
        let instance = store.instances[0]
        shown = instance.id
        XCTAssertEqual(locals.commands(for: instance)[1], [.updateAutomatically, .reachServers(.off, restarts: true)])
        XCTAssertEqual(locals.isOn(.reachServers(.off, restarts: true), for: instance), false)
        locals.perform(.reachServers(.off, restarts: true), on: instance)
        XCTAssertTrue(locals.host.works.isEmpty)
        try XCTUnwrap(agree)()
        await asked(.localServers(.usual, on: true))
        XCTAssertEqual(locals.status(of: .usual).text, "Changing…")
        directed.servers = ["local": "on"]
        directed.say("second-start")
        await until("its console is back") { places == [.install(instance.id), .console(instance.id, nil)] }
        XCTAssertEqual(locals.isOn(locals.commands(for: instance)[1][1], for: instance), true)

        locals.perform(.reachServers(.on, restarts: true), on: instance)
        await asked(.localServers(.usual, on: false))
        XCTAssertEqual(restarts, [true])
    }

    func testAStoppedInstallStaysStoppedWhenItsServersChange() async throws {
        directed.servers = ["local": "on"]
        await found(("local", "stopped", 8080, nil))
        let instance = store.instances[0]
        shown = instance.id
        let command = LocalCommand.reachServers(.on, restarts: false)
        XCTAssertEqual(locals.commands(for: instance)[1], [.updateAutomatically, command])
        XCTAssertNil(command.remark)
        for time in 1...2 {
            if time == 1 { locals.perform(command, on: instance) } else { locals.host.again(.usual) }
            await until("it is asked for") { directed.requests.count { $0 == .localServers(.usual, on: false) } == time }
            directed.say(time == 1 ? "did-not-start" : "second-start")
            await until("it ends") { locals.host.works.isEmpty }
            XCTAssertEqual(locals.host.troubles[.usual] != nil, time == 1)
        }
        XCTAssertEqual(places.last, .install(instance.id))
    }

    func testAYesIsForTheInstallTheQuestionNamed() async throws {
        var agree: (() -> Void)?
        locals.confirmServers = { agree = $2 }
        directed.servers = ["local": "off"]
        await found(("local", "running", 8080, nil))
        locals.perform(.reachServers(.off, restarts: true), on: store.instances[0])
        await found(("local", "running", 9090, nil))
        try XCTUnwrap(agree)()
        XCTAssertTrue(locals.host.works.isEmpty)
    }

    func testASetUpTriedAgainFromItsPageKeepsWhatWasAllowedUntilItHasRun() async {
        locals.host.setUp(.usual, port: .first, localServers: true)
        for now in ["nothing yet", "off"] {
            await until("it is under way") { directed.requests.last == .up(.usual, port: now == "off" ? nil : .first, localServers: true) }
            directed.servers = now == "off" ? ["local": "off"] : [:]
            directed.installs = [("local", "stopped", 8080, nil)]
            directed.say("did-not-start")
            await until("it fails") { locals.host.troubles[.usual] != nil }
            locals.host.again(.usual)
        }
        await until("its first start has decided it") { directed.requests.last == .up(.usual, port: nil) }
    }

    func testAChoiceThatMayNotCountYetIsSaidOnTheFailuresPage() async throws {
        directed.servers = ["local": "on"]
        await found(("local", "running", 8080, nil))
        locals.host.reachServers(.usual, false)
        await asked(.localServers(.usual, on: false))
        directed.say(line: #"{"event":"note","reason":"local_servers_not_in_effect","message":"","hint":null,"details":null}"#)
        directed.say("did-not-start")
        await until("it fails") { locals.host.troubles[.usual] != nil }
        let trouble = try XCTUnwrap(locals.host.troubles[.usual])
        XCTAssertTrue(trouble.serversNotInEffect)
        let sentence = "Until Kaeso restarts, what was chosen before about servers on this Mac may still count."
        XCTAssertTrue(FailureWords(trouble.failure, at: .init(name: "Local", isNew: false, address: "", keepsServers: true)).text.hasSuffix("\n\(sentence)"))
        var unknown = LocalFailure(.other)
        unknown.message = "Something new."
        XCTAssertEqual(FailureWords(unknown, at: .init(name: "Local", isNew: false, address: "", keepsServers: true)).text, "\(sentence)\nKaeso reports:")
    }

    func testWhatSomebodySetByHandIsExplainedAndLeftAlone() async throws {
        directed.servers = ["local": "by_hand", "work": "something_new"]
        await found(("local", "running", 8080, nil), ("work", "running", 8081, nil))
        let command = LocalCommand.reachServers(.byHand, restarts: true)
        XCTAssertEqual(locals.commands(for: store.instances[0])[1], [.updateAutomatically, command])
        XCTAssertEqual(locals.commands(for: store.instances[1])[1], [.updateAutomatically], "a state this app doesn't know")
        XCTAssertEqual(command.remark, "Set by hand in compose.override.yaml, in its folder. Change it there.")
        locals.perform(command, on: store.instances[0])
        XCTAssertTrue(locals.host.works.isEmpty)
        let menu = InstanceMenu(store: store, locals: locals, window: self)
        menu.current = { [store] in store?.instances.first?.id }
        menu.menuNeedsUpdate(menu.menu)
        menu.menu.update()
        let item = try XCTUnwrap(menu.menu.items.first { $0.title == "Reach Servers on This Mac" })
        XCTAssertFalse(item.isEnabled)
        XCTAssertEqual(item.state, .off)
    }

    func testTheQuestionNamesWhatAllowingItMeans() {
        let running = ServersQuestion.alert("Local", restarts: true)
        XCTAssertEqual(running.messageText, "Let “Local” reach servers on this Mac?")
        XCTAssertEqual(running.buttons.map(\.title), ["Allow", "Cancel"])
        XCTAssertTrue(running.informativeText.contains("also those that listen only on 127.0.0.1."))
        XCTAssertTrue(running.informativeText.hasSuffix("Kaeso restarts for this, and running requests end."))
        XCTAssertEqual(ServersQuestion.alert("Local", restarts: false).informativeText, ServersQuestion.consequence)
    }

    func testItsOwnConsoleUpdatesAnInstallWithoutAnUpdater() async {
        await found(("local", "running", 8080, nil))
        let id = store.instances[0].id
        XCTAssertEqual(locals.install(of: id), ShellInstall(automatic: false))
        locals.updates(id, automatically: true)
        XCTAssertEqual(locals.install(of: id), ShellInstall(automatic: true))
        locals.update(id)
        await asked(.update(.usual, stepsByHandDone: false))
        locals.update(id)
        XCTAssertEqual(directed.requests.filter { $0 == .update(.usual, stepsByHandDone: false) }.count, 1, "one is under way")

        let elsewhere = store.add(url: URL(string: "https://kaeso.example.com")!)
        XCTAssertNil(locals.install(of: elsewhere.id))
        locals.updates(elsewhere.id, automatically: true)
        locals.update(elsewhere.id)
        XCTAssertNil(store[elsewhere.id]?.updatesItself)
    }

    func testTheAPIAddressIsTheOneAppsUse() async {
        await found(("local", "running", 8080, nil))
        locals.pasteboard = NSPasteboard(name: NSPasteboard.Name("kaeso.tests.\(UUID().uuidString)"))
        defer { locals.pasteboard.releaseGlobally() }
        locals.perform(.copyAPIAddress, on: store.instances[0])
        XCTAssertEqual(locals.pasteboard.string(forType: .string), "http://localhost:8080/v1")
    }

    func testADeletedOneLeavesTheApp() async {
        await found(("local", "running", 8080, nil))
        locals.host.remove(locals.host.installs[0])
        await asked(.remove(.usual))
        directed.installs = []
        directed.say("remove")
        await until("it is forgotten") { forgotten == ["Local"] }
    }

    func testOneStoppedElsewhereShowsItsPageInsteadOfAnError() async {
        await found(("local", "running", 8080, nil))
        let id = store.instances[0].id
        shown = id
        await locals.reconsider(id)
        XCTAssertEqual(places, [])
        directed.installs = [("local", "stopped", 8080, nil)]
        await locals.reconsider(id)
        XCTAssertEqual(places, [.install(id)])
    }

    func testTheFirstListIsWaitedForButNotForever() async {
        XCTAssertFalse(locals.host.hasListed)
        await locals.host.firstList(patience: {})
        XCTAssertTrue(locals.host.hasListed)

        let host = LocalHost(commands: directed.commands)
        directed.installs = [("local", "running", 8080, nil)]
        Task { await host.look() }
        await host.firstList(patience: { try? await Task.sleep(for: .seconds(3600)) })
        XCTAssertEqual(host.installs.map(\.name), [.usual])
    }

    func testDeletingTakesOnlyTheInstallTheQuestionWasAbout() async throws {
        var agree: (() -> Void)?
        var refused: [String] = []
        locals.confirmDelete = { agree = $1 }
        locals.nothingDeleted = { refused.append($0.name) }
        let removals = { [directed] in directed.requests.filter { $0 == .remove(.usual) }.count }
        for now in [[], [(name: "local", state: "running", port: 9090, update: nil as String?)]] {
            await found(("local", "running", 8080, nil))
            locals.perform(.delete, on: store.instances[0])
            directed.installs = now
            refused = []
            try XCTUnwrap(agree)()
            await until("it says so") { refused == ["Local"] }
            XCTAssertEqual(removals(), 0)
        }
        await found(("local", "running", 8080, nil))
        locals.perform(.delete, on: store.instances[0])
        try XCTUnwrap(agree)()
        await until("it is deleted") { removals() == 1 }
    }

    func testADeletionTriedAgainTakesOnlyThatInstallToo() async throws {
        var refused: [String] = []
        locals.nothingDeleted = { refused.append($0.name) }
        await found(("local", "running", 8080, nil))
        let id = store.instances[0].id
        shown = id
        locals.halted = { id }
        let removals = { [directed] in directed.requests.filter { $0 == .remove(.usual) }.count }
        locals.host.remove(locals.host.installs[0])
        for time in 1...2 {
            await until("it is asked for") { removals() == time }
            directed.say("did-not-start")
            await until("it fails") { locals.host.troubles[.usual] != nil }
            if time == 1 { locals.host.again(.usual) }
        }
        await found(("local", "running", 9090, nil))
        locals.host.again(.usual)
        await until("it says so") { refused == ["Local"] }
        XCTAssertEqual(removals(), 2)
        XCTAssertNil(locals.host.troubles[.usual])
        XCTAssertEqual(places.last, .console(id, nil))
    }

    func testAnAutomaticUpdateThatChangedNothingGivesTheConsoleBack() async throws {
        await found(("local", "running", 8080, "2.0.0"))
        let id = store.instances[0].id
        for (time, showing) in [id, UUID()].enumerated() {
            shown = showing
            places = []
            locals.host.update(.usual, automatic: true)
            await until("it is asked for") { directed.requests.filter { $0 == .update(.usual, stepsByHandDone: false) }.count == time + 1 }
            directed.say("steps-by-hand")
            await until("it ends") { locals.host.works.isEmpty }
            XCTAssertNil(locals.host.troubles[.usual])
            XCTAssertEqual(places, showing == id ? [.install(id), .console(id, nil)] : [])
        }
    }

    func testAStopCountsAlthoughDockerHangs() async {
        locals = LocalInstances(store: store, host: LocalHost(commands: directed.commands, pause: { throw CancellationError() }, patience: { _ in }))
        await found(("local", "running", 8080, nil))
        locals.host.stop(.usual)
        await asked(.down(.usual))
        directed.hangs = true
        directed.say("down")
        await until("it ends") { locals.host.works.isEmpty }
        XCTAssertEqual(InstallPage.Stage(of: .usual, in: locals.host), .stopped)
    }

    func testCancellingTheWayToASetupLinkIsNotTheStartOfTheNextOne() async {
        await found(("local", "running", 8080, nil))
        let id = store.instances[0].id
        shown = id
        let starts = { [directed] in directed.requests.filter { $0 == .up(.usual, port: nil) }.count }
        locals.needsSetupLink(id)
        await until("it asks") { starts() == 1 }
        directed.say("cancelled")
        await until("the console is back") { places.last == .console(id, nil) }
        locals.needsSetupLink(id)
        for _ in 0..<50 { await Task.yield() }
        XCTAssertEqual(starts(), 1)
        locals.host.restart(.usual)
        await asked(.restart(.usual))
        directed.say("start-without-account")
        await until("a start brings one") { if case .console(id, .some) = places.last { true } else { false } }
        locals.needsSetupLink(id)
        await until("and it is asked for again") { starts() == 2 }
    }

    func testAStartThatFailsMayBringTheSetupLinkNextTime() async {
        await found(("local", "running", 8080, nil))
        let id = store.instances[0].id
        let starts = { [directed] in directed.requests.filter { $0 == .up(.usual, port: nil) }.count }
        for (time, ending) in ["did-not-start", "did-not-start", "second-start"].enumerated() {
            locals.needsSetupLink(id)
            await until("it asks") { starts() == time + 1 }
            directed.say(ending)
            await until("it ends") { locals.host.works.isEmpty }
        }
        locals.needsSetupLink(id)
        for _ in 0..<50 { await Task.yield() }
        XCTAssertEqual(starts(), 3, "a start that says there is no link isn't asked again")
    }

    func testDeletingNeedsTheInstallsName() {
        let prompt = DeletePrompt("Local", name: .usual)
        XCTAssertEqual(prompt.alert.messageText, "Delete “Local” from this Mac?")
        XCTAssertFalse(prompt.alert.buttons[0].isEnabled)
        for (typed, enabled) in [("", false), ("loca", false), ("local", true), ("Work", false), ("Local", true), (" LOCAL ", true), ("local work", false)] {
            prompt.field.stringValue = typed
            prompt.controlTextDidChange(Notification(name: NSControl.textDidChangeNotification))
            XCTAssertEqual(prompt.alert.buttons[0].isEnabled, enabled, typed)
        }
        let renamed = DeletePrompt("Mein Büro", name: InstallName("work")!)
        for typed in ["mein büro", "work"] {
            renamed.field.stringValue = typed
            renamed.controlTextDidChange(Notification(name: NSControl.textDidChangeNotification))
            XCTAssertTrue(renamed.alert.buttons[0].isEnabled, typed)
        }
    }
}

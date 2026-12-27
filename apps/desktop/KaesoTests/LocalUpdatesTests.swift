import AppKit
import XCTest
@testable import Kaeso

@MainActor
final class LocalUpdatesTests: XCTestCase {
    private let suite = DefaultsSuite()
    private let directed = DirectedCommands()
    private var store: InstanceStore!
    private var locals: LocalInstances!
    private var updates: LocalUpdates!
    private let center = NotificationCenter()
    private var clock = Date(timeIntervalSince1970: 1_800_000_000)
    private var moment = QuietInstaller.Moment(active: false, idle: 3600, onScreen: false)

    override func setUp() async throws {
        store = InstanceStore(defaults: suite.defaults)
        locals = LocalInstances(store: store, host: LocalHost(commands: directed.commands, pause: { throw CancellationError() }))
        let quiet = QuietInstaller(now: { [unowned self] in clock }, moment: { [unowned self] in moment }, center: center, every: nil)
        updates = LocalUpdates(store: store, host: locals.host, quiet: quiet, now: { [unowned self] in clock })
        directed.installs = [("local", "running", 8080, "1.4.0"), ("work", "running", 8081, "1.4.0")]
        await locals.host.look()
        clock += 3600
    }

    override func tearDown() async throws { suite.remove() }

    private func until(_ what: String, _ condition: () -> Bool) async {
        for _ in 0..<10_000 where !condition() { await Task.yield() }
        XCTAssertTrue(condition(), what)
    }

    private var asked: [HelperRequest] { directed.requests.filter { if case .update = $0 { true } else { false } } }

    func testNothingUpdatesUntilSomeoneChoosesIt() async {
        await updates.quiet.tick()
        await updates.moment()
        XCTAssertEqual(asked, [])
        XCTAssertTrue(updates.quiet.paused)
    }

    func testOnlyTheChosenOneUpdatesAndOnlyInAQuietMoment() async {
        locals.perform(.updateAutomatically, on: store.instances[1])
        moment = .init(active: true, idle: 0, onScreen: true)
        await updates.quiet.tick()
        XCTAssertNil(locals.host.works[InstallName("work")!])
        moment = .init(active: false, idle: 3600, onScreen: false)
        await updates.quiet.tick()
        await until("it updates") { asked == [.update(InstallName("work")!, stepsByHandDone: false)] }
        XCTAssertEqual(locals.host.works[InstallName("work")!]?.isAutomatic, true)
    }

    func testItWaitsUntilTheAppWasTenMinutesInTheBackground() async {
        locals.perform(.updateAutomatically, on: store.instances[0])
        moment = .init(active: false, idle: 0, onScreen: true)
        center.post(name: NSApplication.didResignActiveNotification, object: nil)
        clock += 9 * 60
        await updates.quiet.tick()
        for _ in 0..<50 { await Task.yield() }
        XCTAssertEqual(asked, [])
        clock += 60
        updates.quiet.isBusy = { true }
        await updates.quiet.tick()
        for _ in 0..<50 { await Task.yield() }
        XCTAssertEqual(asked, [], "something is under way")
        updates.quiet.isBusy = { false }
        await updates.quiet.tick()
        await until("it updates") { asked.count == 1 }
    }

    func testAReleaseWithStepsByHandWaitsForItsOwnerInSilence() async {
        locals.perform(.updateAutomatically, on: store.instances[0])
        await updates.moment()
        await until("it updates") { asked.count == 1 }
        directed.say("steps-by-hand")
        await until("it ends") { locals.host.works.isEmpty }
        XCTAssertEqual(locals.host.troubles, [:])
        XCTAssertEqual(locals.status(of: .usual).text, "Running, update available")
        await updates.moment()
        XCTAssertTrue(locals.host.works.isEmpty, "not again")
        directed.installs[0].update = "1.5.0"
        await locals.host.look()
        await updates.moment()
        XCTAssertEqual(locals.host.works[.usual]?.kind, .update)
    }

    func testAnUpdateThatLeftItDownIsShown() async {
        locals.perform(.updateAutomatically, on: store.instances[0])
        await updates.moment()
        await until("it updates") { asked.count == 1 }
        directed.say("did-not-start")
        await until("it ends") { locals.host.works.isEmpty }
        XCTAssertEqual(locals.host.troubles[.usual]?.failure.reason, .didNotStart(service: "gateway"))
    }

    func testTheChoiceSurvivesTheAppAndGoesWithTheInstall() async {
        locals.perform(.updateAutomatically, on: store.instances[0])
        XCTAssertEqual(InstanceStore(defaults: suite.defaults).instances.map(\.updatesItself), [true, nil])
        directed.installs = []
        await locals.host.look()
        XCTAssertEqual(store.instances.map(\.updatesItself), [nil, nil])
        XCTAssertTrue(updates.quiet.paused)
    }

    func testQuittingEndsTheCommandAndWaitsForItsLastWord() async {
        locals.host.update(.usual)
        await until("it updates") { asked.count == 1 }
        var ended = false
        Task { await locals.host.stopAll(patience: { try? await Task.sleep(for: .seconds(3600)) }); ended = true }
        await until("it is cancelled") { directed.cancelled == 1 }
        XCTAssertFalse(ended)
        directed.say("cancelled")
        await until("the app may quit") { ended }

        locals.host.update(.usual)
        await until("it updates") { asked.count == 2 }
        await locals.host.stopAll(patience: {})
        XCTAssertTrue(locals.host.works.isEmpty, "a command that hangs doesn't hold the app")
    }
}

@MainActor
final class LocalNoticesTests: XCTestCase {
    private final class Board: NoticeBoard {
        var allows = true
        var questions = 0
        var posted: [LocalNotice] = []
        func isAllowed() async -> Bool { questions += 1; return allows }
        func post(_ notice: LocalNotice) async { posted.append(notice) }
    }

    private let board = Board()
    private lazy var notices = LocalNotices(board: board)

    private func work(_ kind: LocalWork.Kind, _ recording: String, automatic: Bool = false) -> LocalWork {
        var work = LocalWork(kind, .usual)
        work.isAutomatic = automatic
        for line in DirectedCommands.events(recording) { LocalEvent(line: Data(line.utf8)).map { work.take($0, at: .now) } }
        return work
    }

    private func settle() async { for _ in 0..<50 { await Task.yield() } }

    func testWhoeverWaitsElsewhereIsToldAndAskedOnlyThen() async {
        XCTAssertEqual(board.questions, 0)
        notices.finished(work(.setUp, "first-install"), called: "Local", hasAccount: false)
        await settle()
        XCTAssertEqual(board.questions, 1)
        XCTAssertEqual(board.posted, [LocalNotice(install: .usual, title: "Kaeso is ready", text: "Create your account to get started.")])
        notices.finished(work(.update, "update"), called: "Local", hasAccount: true)
        await settle()
        XCTAssertEqual(board.posted.last, LocalNotice(install: .usual, title: "Kaeso is up to date", text: "“Local” is running on this Mac."))
    }

    func testAFailureIsTold() async {
        notices.failed(work(.setUp, "did-not-start"), FailureWords(LocalFailure(.didNotStart(service: "gateway")), at: .init(name: "Local", isNew: true, address: "localhost:8080")))
        await settle()
        XCTAssertEqual(board.posted, [LocalNotice(install: .usual, title: "Kaeso didn’t start", text: "The gateway didn’t get ready. The logs say why.")])
    }

    func testNobodyIsToldWhatTheySeeOrDidNotWaitFor() async {
        notices.finished(work(.start, "second-start"), called: "Local", hasAccount: true)
        notices.finished(work(.stop, "down"), called: "Local", hasAccount: true)
        notices.finished(work(.update, "update", automatic: true), called: "Local", hasAccount: true)
        notices.isSeen = { $0 == .usual }
        notices.finished(work(.setUp, "first-install"), called: "Local", hasAccount: false)
        await settle()
        XCTAssertEqual(board.questions, 0)
        XCTAssertEqual(board.posted, [])
    }

    func testWhoeverSaysNoIsLeftAlone() async {
        board.allows = false
        notices.finished(work(.setUp, "first-install"), called: "Local", hasAccount: false)
        await settle()
        XCTAssertEqual(board.posted, [])
    }
}

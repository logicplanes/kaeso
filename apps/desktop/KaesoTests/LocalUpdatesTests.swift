import AppKit
import os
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

}

@MainActor
final class QuittingTests: XCTestCase {
    private let directed = DirectedCommands()
    private let waits = OSAllocatedUnfairLock(initialState: [Duration]())
    private var overdue = AsyncStream.makeStream(of: Void.self)
    private var questions: [LocalWork.Kind] = []
    private let install = try! JSONDecoder().decode(LocalInstall.self, from: Data(#"{"name":"local","state":"running","url":"http://localhost:8080","port":8080}"#.utf8))

    override func setUp() async throws { directed.installs = [("local", "running", 8080, nil)] }

    private func until(_ what: String, _ condition: () -> Bool) async {
        for _ in 0..<10_000 where !condition() { await Task.yield() }
        XCTAssertTrue(condition(), what)
    }

    // Waits only end when the test says that they were long enough.
    private func host(_ begin: (LocalHost) -> Void, through last: String?, of recording: String) async -> LocalHost {
        overdue = AsyncStream.makeStream(of: Void.self)
        let host = LocalHost(commands: directed.commands, pause: {}, patience: { [waits, stream = overdue.stream] time in
            guard time > .seconds(2) else { return }
            waits.withLock { $0.append(time) }
            for await _ in stream { break }
        })
        let before = directed.requests.count
        begin(host)
        await until("it begins") { directed.requests.dropFirst(before).contains { ![.check, .list].contains($0) } }
        if let last {
            directed.say(recording, through: last)
            await until("it is there") { host.works[.usual]?.lines.isEmpty == false }
            for _ in 0..<20 { await Task.yield() }
        }
        return host
    }

    private func quit(_ host: LocalHost, anyway: Bool = false) -> () -> Bool? {
        var answer: Bool?
        Task { answer = await host.windUp { questions.append($0.kind); return anyway } }
        return { answer }
    }

    func testWhatWouldLeaveAnInstallHalfwayEndsFirst() async {
        let cases: [(LocalHost) -> Void] = [{ [install] in $0.remove(install) }, { $0.stop(.usual) }, { $0.restart(.usual) }, { $0.start(.usual) }]
        for (begin, recording) in zip(cases, ["remove", "down", "second-start", "second-start"]) {
            let host = await host(begin, through: #""docker","state":"done""#, of: recording)
            let answer = quit(host)
            for _ in 0..<100 { await Task.yield() }
            XCTAssertEqual(directed.cancelled, 0, recording)
            XCTAssertNil(answer(), recording)
            directed.say(recording, from: #""docker","state":"done""#)
            await until("the app may quit after \(recording)") { answer() == true }
        }
        XCTAssertEqual(questions, [])
    }

    func testAnUpdateIsCancelledOnlyBeforeItChangesAnything() async {
        for last in [nil, #""release","state":"running""#, #""done":293601280"#] {
            let before = directed.cancelled
            let host = await host({ $0.update(.usual, automatic: true) }, through: last, of: "update")
            let answer = quit(host)
            await until("it is cancelled") { directed.cancelled == before + 1 }
            XCTAssertNil(answer(), "its last word is waited for")
            directed.say("cancelled")
            await until("the app may quit") { answer() == true }
        }
        let before = directed.cancelled
        for last in [#""images","state":"done""#, #""databases","state":"running""#] {
            let host = await host({ $0.update(.usual, automatic: true) }, through: last, of: "update")
            let answer = quit(host)
            for _ in 0..<100 { await Task.yield() }
            XCTAssertEqual(directed.cancelled, before, last)
            directed.say("update", from: last)
            await until("the app may quit") { answer() == true }
        }
    }

    // One wait of AppKit takes one reply.
    func testQuittingTwiceIsAnsweredOnce() async {
        let host = await host({ $0.stop(.usual) }, through: #""docker","state":"done""#, of: "down")
        let quitting = Quitting(host: host) { [unowned self] in questions.append($0.work.kind); return true }
        var replies: [Bool] = []
        XCTAssertEqual(quitting.answer { replies.append($0) }, .terminateLater)
        XCTAssertTrue(quitting.isUnderWay)
        XCTAssertEqual(quitting.answer { replies.append($0) }, .terminateCancel)
        directed.say("down", from: #""docker","state":"done""#)
        await until("it answers") { !replies.isEmpty }
        for _ in 0..<100 { await Task.yield() }
        XCTAssertEqual(replies, [true])
        XCTAssertEqual(questions, [])
    }

    func testWhatGoesOnLaterIsAskedAboutBeforeItEnds() async {
        for agrees in [false, true] {
            let before = directed.cancelled
            let host = await host({ $0.setUp(.usual, port: .first) }, through: #""done":293601280"#, of: "first-install")
            let quitting = Quitting(host: host) { [unowned self] in questions.append($0.work.kind); return agrees }
            var replies: [Bool] = []
            questions = []
            XCTAssertEqual(quitting.answer { replies.append($0) }, agrees ? .terminateLater : .terminateCancel)
            XCTAssertEqual(quitting.isUnderWay, agrees)
            XCTAssertEqual(questions, [.setUp])
            if agrees { await until("it is cancelled") { directed.cancelled == before + 1 } }
            directed.say("cancelled")
            await until("it ends") { host.works.isEmpty && replies == (agrees ? [true] : []) }
        }
        let idle = Quitting(host: LocalHost(commands: directed.commands)) { _ in XCTFail("nothing to ask"); return false }
        XCTAssertEqual(idle.answer { _ in XCTFail("no reply to an answer given at once") }, .terminateNow)
    }

    func testAfterAMinuteItAsks() async {
        for anyway in [false, true] {
            let host = await host({ [install] in $0.remove(install) }, through: #""delete","state":"running""#, of: "remove")
            questions = []
            let answer = quit(host, anyway: anyway)
            await until("it waits") { waits.withLock { $0.last } == .seconds(60) }
            XCTAssertEqual(questions, [])
            overdue.continuation.yield()
            await until("it asks") { questions == [.remove] }
            if anyway {
                await until("it is cancelled") { directed.cancelled == 1 && waits.withLock { $0.last } == .seconds(10) }
                XCTAssertNil(answer())
                // A command that hangs doesn't hold the app.
                overdue.continuation.yield()
            }
            await until("it answers") { answer() == anyway }
            XCTAssertEqual(directed.cancelled, anyway ? 1 : 0)
            directed.end()
            waits.withLock { $0 = [] }
        }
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

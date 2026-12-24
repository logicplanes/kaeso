import XCTest
@testable import Kaeso

final class WindowRecoveryTests: XCTestCase {
    private func url(_ code: Int) -> NSError { NSError(domain: NSURLErrorDomain, code: code) }

    func testNetworkErrorsSayWhatWentWrong() {
        XCTAssertEqual(PageProblem.classify(url(NSURLErrorNotConnectedToInternet)), .offline)
        XCTAssertEqual(PageProblem.classify(url(NSURLErrorCannotFindHost)), .hostNotFound)
        XCTAssertEqual(PageProblem.classify(url(NSURLErrorCannotConnectToHost)), .unreachable)
        XCTAssertEqual(PageProblem.classify(url(NSURLErrorTimedOut)), .timedOut)
        XCTAssertEqual(PageProblem.classify(url(NSURLErrorServerCertificateUntrusted)), .certificate)
        XCTAssertEqual(PageProblem.classify(url(NSURLErrorSecureConnectionFailed)), .secureConnection)
    }

    func testStoppedLoadsAreNoProblem() {
        XCTAssertNil(PageProblem.classify(url(NSURLErrorCancelled)))
        XCTAssertNil(PageProblem.classify(NSError(domain: "WebKitErrorDomain", code: 102)))
        XCTAssertNil(PageProblem.classify(NSError(domain: "WebKitErrorDomain", code: 204)))
        XCTAssertEqual(PageProblem.classify(NSError(domain: "WebKitErrorDomain", code: 103)), .restrictedPort)
    }

    func testOnlyAProxysErrorsCountAsTheGatewayBeingDown() {
        XCTAssertEqual(PageProblem.gateway(status: 502), .gateway(502))
        XCTAssertEqual(PageProblem.gateway(status: 504), .gateway(504))
        XCTAssertNil(PageProblem.gateway(status: 500))
        XCTAssertNil(PageProblem.gateway(status: 404))
        XCTAssertNil(PageProblem.gateway(status: 200))
    }

    func testTheProblemSaysWhetherTheAppKeepsTrying() {
        XCTAssertEqual(PageProblem.offline.recovery, .whenOnline)
        XCTAssertEqual(PageProblem.unreachable.recovery, .keepTrying)
        XCTAssertEqual(PageProblem.gateway(503).recovery, .keepTrying)
        XCTAssertEqual(PageProblem.certificate.recovery, .manual)
        XCTAssertEqual(PageProblem.offline.waitingNote, "Waiting for a connection…")
        XCTAssertEqual(PageProblem.unreachable.waitingNote, "Trying again automatically…")
        XCTAssertNil(PageProblem.certificate.waitingNote)
    }

    func testTheProblemNamesTheInstance() {
        XCTAssertEqual(PageProblem.unreachable.title(host: "kaeso.example.com"), "Can’t reach kaeso.example.com")
        XCTAssertEqual(PageProblem.gateway(502).message, "The server in front of Kaeso answered with error 502. The gateway may be restarting.")
    }

    func testANewNetworkCuresAllButAPortAndACrashingPage() {
        XCTAssertTrue(PageProblem.offline.retriesWhenNetworkChanges)
        XCTAssertTrue(PageProblem.certificate.retriesWhenNetworkChanges)
        XCTAssertFalse(PageProblem.restrictedPort.retriesWhenNetworkChanges)
        XCTAssertFalse(PageProblem.crashed.retriesWhenNetworkChanges)
    }

    func testRetriesBackOffToOnceAMinute() {
        XCTAssertEqual(RetrySchedule.delay(after: 0), 2)
        XCTAssertEqual(RetrySchedule.delay(after: 1), 5)
        XCTAssertEqual(RetrySchedule.delay(after: 5), 60)
        XCTAssertEqual(RetrySchedule.delay(after: 40), 60)
        XCTAssertEqual(RetrySchedule.delay(after: -1), 2)
    }

    func testAPageThatKeepsCrashingStopsReloading() {
        let clock = SteppingClock()
        var crashes: [Date] = []
        for _ in 0..<2 {
            crashes.append(clock.now)
            clock.advance(by: 5)
        }
        XCTAssertFalse(CrashGuard.shouldGiveUp(after: crashes, now: clock.now))
        crashes.append(clock.now)
        XCTAssertTrue(CrashGuard.shouldGiveUp(after: crashes, now: clock.now))
        clock.advance(by: 120)
        XCTAssertFalse(CrashGuard.shouldGiveUp(after: crashes, now: clock.now))
    }

    func testTheNetworkComesBackWhenOnlineOrOnAnotherInterface() {
        typealias State = NetworkMonitor.State
        XCTAssertTrue(NetworkMonitor.cameBack(from: State(online: false, interfaces: []), to: State(online: true, interfaces: ["en0"])))
        XCTAssertTrue(NetworkMonitor.cameBack(from: State(online: true, interfaces: ["en0"]), to: State(online: true, interfaces: ["en1"])))
        XCTAssertFalse(NetworkMonitor.cameBack(from: State(online: true, interfaces: ["en0"]), to: State(online: true, interfaces: ["en0"])))
        XCTAssertFalse(NetworkMonitor.cameBack(from: State(online: true, interfaces: ["en0"]), to: State(online: false, interfaces: [])))
    }

    func testAConsoleThatShowedBeforeIsAwaitedLongerThanAPlainPage() {
        XCTAssertGreaterThan(PageRecovery.revealDelay(expectsConsole: true), PageRecovery.revealDelay(expectsConsole: false))
        XCTAssertLessThanOrEqual(PageRecovery.revealDelay(expectsConsole: true), .seconds(3))
    }

    @MainActor
    func testAPortNoPageMayUseSaysSoInsteadOfLeavingTheWindowBlank() async {
        let page = InstancePage(
            instance: .example("Northwind", url: "http://localhost:9"),
            geometry: ShellGeometry(titlebar: 52, leading: 120),
            appearance: ShellAppearance(sidebar: "solid", transparency: 0, styles: ["solid"]),
            methods: AuthMethodsReader { _ in throw URLError(.cannotFindHost) }
        )
        defer { page.stopRecovering() }
        let failed = expectation(description: "the page says why it can't open")
        failed.assertForOverFulfill = false
        let delegate = RecordingPageDelegate()
        delegate.onChange = { if $0.problem != nil { failed.fulfill() } }
        page.delegate = delegate
        await fulfillment(of: [failed], timeout: 10)
        XCTAssertEqual(page.problem, .restrictedPort)
        XCTAssertFalse(page.isWaiting)
    }
}

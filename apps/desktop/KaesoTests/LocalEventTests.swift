import XCTest
@testable import Kaeso

@MainActor
final class LocalEventTests: XCTestCase {
    private func events(_ name: String) -> [LocalEvent] {
        DirectedCommands.events(name).compactMap { LocalEvent(line: Data($0.utf8)) }
    }

    private func work(_ name: String, through last: Int? = nil) -> LocalWork {
        var work = LocalWork(.setUp, .usual)
        for event in events(name).prefix(last ?? .max) { work.take(event, at: .now) }
        return work
    }

    func testEveryLineOfEveryRecordingIsUnderstood() {
        for name in ["cancelled", "did-not-start", "disk-full", "docker-missing", "docker-started", "down", "first-install", "port-taken", "remove", "second-start", "steps-by-hand", "update"] {
            XCTAssertEqual(events(name).count, DirectedCommands.events(name).count, name)
            XCTAssertEqual(events(name).filter(\.isLast).count, 1, name)
        }
    }

    func testAFirstInstallGoesThroughItsSteps() throws {
        XCTAssertEqual(work("first-install", through: 1).lines.map(\.step), [.docker, .release, .images, .databases, .gateway, .answer])
        XCTAssertTrue(work("first-install").lines.allSatisfy { $0.state == .done })
        guard case .done(let result) = events("first-install").last else { return XCTFail("no result") }
        XCTAssertEqual(result.url?.absoluteString, "http://localhost:8080")
        XCTAssertEqual(result.setup?.url.path(), "/setup")
    }

    func testTheDownloadShowsMegabytesAndThenThatItUnpacks() {
        let lines = DirectedCommands.events("first-install")
        let first = lines.firstIndex { $0.contains(#""unit":"bytes""#) }!
        let whole = lines.lastIndex { $0.contains(#""unit":"bytes""#) }!
        let parts = work("first-install", through: first)
        XCTAssertNil(parts.bar)
        XCTAssertEqual(parts.detail, "Part 1 of 3")
        let some = work("first-install", through: first + 1)
        XCTAssertEqual(some.detail, "31 MB of 419 MB")
        XCTAssertEqual(some.bar ?? 0, 0.075, accuracy: 0.001)
        let all = work("first-install", through: whole + 1)
        XCTAssertNil(all.bar)
        XCTAssertEqual(all.detail, "Unpacking…")
    }

    func testTheSetupLinkTellsNothingAboutItself() throws {
        let install = URL(string: "http://localhost:8080")!
        let link = try XCTUnwrap(SetupLink("http://localhost:8080/setup#token=secret", of: install))
        for text in ["\(link)", String(describing: link), String(reflecting: link), "\([link])"] {
            XCTAssertFalse(text.contains("secret"), text)
        }
        var dumped = ""
        dump(link, to: &dumped)
        XCTAssertFalse(dumped.contains("secret"), dumped)
        XCTAssertNil(SetupLink("http://localhost:8081/setup#token=secret", of: install))
        XCTAssertNil(SetupLink("https://example.com/setup#token=secret", of: install))
        XCTAssertNil(SetupLink("http://localhost:8080/other#token=secret", of: install))
    }

    func testTheDockShowsTheDownloadAndNothingForAShortStart() {
        let events = events("first-install")
        func dock(_ kind: LocalWork.Kind, after count: Int) -> DockTile.Load? {
            var work = LocalWork(kind, .usual)
            for event in events.prefix(count) { work.take(event, at: .now) }
            return work.dock
        }
        XCTAssertEqual(dock(.setUp, after: 0), DockTile.Load(fraction: 0))
        XCTAssertEqual(dock(.setUp, after: 5), DockTile.Load(fraction: 0))
        XCTAssertEqual(dock(.setUp, after: 9), DockTile.Load(fraction: 0.35))
        XCTAssertEqual(dock(.setUp, after: 11), DockTile.Load(fraction: 1))
        XCTAssertEqual(dock(.setUp, after: 15), DockTile.Load(fraction: 1))
        var start = LocalWork(.start, .usual)
        for event in self.events("second-start") { start.take(event, at: .now) }
        XCTAssertNil(start.dock)
        XCTAssertEqual(dock(.update, after: 9), DockTile.Load(fraction: 0.35))
    }

    func testFailuresBringTheirReasonAndDetails() {
        func reason(_ name: String) -> LocalFailure.Reason? {
            if case .failed(let failure) = events(name).last { failure.reason } else { nil }
        }
        XCTAssertEqual(reason("disk-full"), .diskFull(needed: 5_000_000_000, free: nil))
        XCTAssertEqual(reason("did-not-start"), .didNotStart(service: "gateway"))
        XCTAssertEqual(reason("docker-missing"), .dockerMissing)
        XCTAssertEqual(reason("cancelled"), .cancelled)
        XCTAssertEqual(reason("steps-by-hand"), .stepsByHand(version: "2.0.0", notes: URL(string: "https://github.com/logicplanes/kaeso/releases/tag/v2.0.0")))
    }

    func testANewerCommandsLinesAreSkippedAndItsNewStepsTakeTheirPlace() {
        XCTAssertNil(LocalEvent(line: Data(#"{"event":"weather","sun":true}"#.utf8)))
        XCTAssertNil(LocalEvent(line: Data("not json".utf8)))
        var work = work("first-install", through: 3)
        work.take(.running(.settings, nil), at: .now)
        XCTAssertEqual(work.lines.map(\.step), [.docker, .settings, .release, .images, .databases, .gateway, .answer])
    }
}

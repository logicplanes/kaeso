import XCTest
@testable import Kaeso

@MainActor
final class DownloadNameTests: XCTestCase {
    private let folder = URL(filePath: "/Users/owner/Downloads", directoryHint: .isDirectory)

    private func freeName(_ name: String, taken: Set<String> = []) -> String {
        DownloadCoordinator.freeName(for: name, in: folder) { taken.contains($0.lastPathComponent) }.lastPathComponent
    }

    func testAFreeNameIsKept() {
        XCTAssertEqual(freeName("usage-2026-11.csv"), "usage-2026-11.csv")
        XCTAssertEqual(DownloadCoordinator.freeName(for: "keys.json", in: folder) { _ in false }.path, "/Users/owner/Downloads/keys.json")
    }

    func testATakenNameCountsUpBeforeTheExtension() {
        XCTAssertEqual(freeName("report.csv", taken: ["report.csv"]), "report 2.csv")
        XCTAssertEqual(freeName("report.csv", taken: ["report.csv", "report 2.csv", "report 3.csv"]), "report 4.csv")
    }

    func testANameWithoutAnExtensionCountsUpAtTheEnd() {
        XCTAssertEqual(freeName("README", taken: ["README"]), "README 2")
        XCTAssertEqual(freeName(".env", taken: [".env"]), ".env 2")
    }

    func testOnlyTheLastExtensionMoves() {
        XCTAssertEqual(freeName("logs.tar.gz", taken: ["logs.tar.gz"]), "logs.tar 2.gz")
    }

    func testSlashesAndColonsCannotLeaveTheFolder() {
        XCTAssertEqual(freeName("../../.ssh/config"), "..-..-.ssh-config")
        XCTAssertEqual(freeName("12:30 export.csv"), "12-30 export.csv")
        let url = DownloadCoordinator.freeName(for: "a/b/c.txt", in: folder) { _ in false }
        XCTAssertEqual(url.deletingLastPathComponent().path, folder.path)
    }

    func testWhenEveryNumberIsTakenTheNameGetsAUniquePrefix() {
        var taken: Set<String> = ["export.csv"]
        for n in 2...999 { taken.insert("export \(n).csv") }
        let name = freeName("export.csv", taken: taken)
        XCTAssertTrue(name.hasSuffix("-export.csv"), name)
        XCTAssertNotNil(UUID(uuidString: String(name.dropLast("-export.csv".count))), name)
    }
}

final class ZoomTests: XCTestCase {
    func testStepsMoveAlongTheLevels() {
        XCTAssertEqual(Zoom.step(1, by: 1), 1.1)
        XCTAssertEqual(Zoom.step(1, by: -1), 0.9)
        XCTAssertEqual(Zoom.step(1.25, by: 2), 1.75)
        XCTAssertEqual(Zoom.step(0.9, by: -2), 0.75)
    }

    func testEachInstanceKeepsItsZoomUntilItIsForgotten() {
        let suite = DefaultsSuite()
        defer { suite.remove() }
        let defaults = suite.defaults
        let first = UUID(), second = UUID()
        XCTAssertEqual(Zoom.level(for: first, in: defaults), 1)
        Zoom.save(1.25, for: first, in: defaults)
        Zoom.save(0.9, for: second, in: defaults)
        XCTAssertEqual(Zoom.level(for: first, in: defaults), 1.25)
        Zoom.forget(first, in: defaults)
        XCTAssertEqual(Zoom.level(for: first, in: defaults), 1)
        XCTAssertEqual(Zoom.level(for: second, in: defaults), 0.9)
    }

    func testStepsStopAtTheEnds() {
        XCTAssertEqual(Zoom.step(2, by: 1), 2)
        XCTAssertEqual(Zoom.step(0.75, by: -1), 0.75)
        XCTAssertEqual(Zoom.step(1, by: 100), 2)
        XCTAssertEqual(Zoom.step(1, by: -100), 0.75)
    }

    func testALevelBetweenStepsSnapsToTheNearest() {
        XCTAssertEqual(Zoom.step(1.12, by: 1), 1.25)
        XCTAssertEqual(Zoom.step(1.12, by: 0), 1.1)
        XCTAssertEqual(Zoom.step(3, by: 0), 2)
        XCTAssertEqual(Zoom.step(0.1, by: 1), 0.85)
    }

    func testLevelsRiseAndIncludeActualSize() {
        XCTAssertEqual(Zoom.levels, Zoom.levels.sorted())
        XCTAssertTrue(Zoom.levels.contains(1))
    }
}

final class UserAgentTests: XCTestCase {
    func testNamesSafariAndKaesoButNotTheAppsVersion() throws {
        let pattern = try NSRegularExpression(pattern: #"^Version/[0-9.]+ Safari/605\.1\.15 Kaeso$"#)
        let name = UserAgent.applicationName
        XCTAssertNotNil(pattern.firstMatch(in: name, range: NSRange(name.startIndex..., in: name)), name)
    }
}

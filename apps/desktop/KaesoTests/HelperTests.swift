import XCTest
@testable import Kaeso

// The helper for real: the sandboxed app starts it, and it runs the stand-in for the `kaeso` command, which needs no Docker.
final class HelperTests: XCTestCase {
    private func text(_ run: LocalRun, onLines: ((String) -> Void)? = nil) async throws -> String {
        var all = Data()
        for try await lines in run.output {
            all.append(lines)
            onLines?(String(decoding: lines, as: UTF8.self))
        }
        return String(decoding: all, as: UTF8.self)
    }

    func testTheAppItselfIsSandboxed() {
        XCTAssertNotNil(ProcessInfo.processInfo.environment["APP_SANDBOX_CONTAINER_ID"])
    }

    // Docker keeps its sign-ins for registries in the keychain, which a session of the helper's own can't open: every download
    // failed there.
    func testTheHelperSharesTheSessionOfTheApp() throws {
        let helper = try XCTUnwrap(Bundle(url: Bundle.main.bundleURL.appending(path: "Contents/XPCServices/KaesoHelper.xpc")))
        let service = try XCTUnwrap(helper.object(forInfoDictionaryKey: "XPCService") as? [String: Any])
        XCTAssertEqual(service["JoinExistingSession"] as? Bool, true)
    }

    func testTheHelperRunsTheCommandAndTheAppHearsItsAnswer() async throws {
        let answer = try await text(Helper().start(.check))
        let check = try JSONDecoder().decode(DockerCheck.self, from: Data(answer.utf8))
        XCTAssertEqual(check.docker.state, .running)
    }

    func testLinesArriveWhileTheCommandWorks() async throws {
        let name = try XCTUnwrap(InstallName("apptest-stream"))
        var pieces = 0
        let all = try await text(Helper().start(.up(name, port: InstallPort(18_080)))) { _ in pieces += 1 }
        XCTAssertGreaterThan(pieces, 5)
        XCTAssertTrue(all.hasPrefix(#"{"event":"hello""#), all)
        XCTAssertTrue(all.contains(#""event":"done""#), all)
        _ = try await text(Helper().start(.remove(name)))
    }

    func testWhatTheTerminalWorksWithStaysAsItIs() async throws {
        let name = try XCTUnwrap(InstallName("apptest-choice"))
        let all = try await text(Helper().start(.up(name, port: nil)))
        XCTAssertTrue(all.contains(#""current":false"#), all)
        _ = try await text(Helper().start(.remove(name)))
    }

    func testCancellingEndsTheCommandWithItsLastWord() async throws {
        let name = try XCTUnwrap(InstallName("apptest-cancel"))
        let run = Helper().start(.up(name, port: nil))
        var all = ""
        for try await lines in run.output {
            all += String(decoding: lines, as: UTF8.self)
            if all.contains(#""step":"images""#) { run.cancel() }
        }
        XCTAssertTrue(all.contains(#""reason":"cancelled""#), all)
        XCTAssertFalse(all.contains(#""event":"done""#), all)
    }
}

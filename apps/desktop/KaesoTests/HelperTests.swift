import os
import XCTest
@testable import Kaeso

// The helper for real: the sandboxed app starts it, and it runs the stand-in for the `kaeso` command, which needs no Docker.
final class HelperTests: XCTestCase {
    private func text(_ run: LocalRun, onLines: ((String) -> Void)? = nil) async throws -> String {
        var all = Data()
        for try await piece in run.output {
            all.append(piece.lines)
            onLines?(String(decoding: piece.lines, as: UTF8.self))
            piece.used()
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

    func testTheChoiceAboutServersOnThisMacReachesTheCommand() async throws {
        let name = try XCTUnwrap(InstallName("apptest-servers"))
        func servers() async throws -> LocalInstall.Servers? {
            let list = try JSONDecoder().decode(LocalList.self, from: Data(try await text(Helper().start(.list)).utf8))
            return list.installs.first { $0.name == name }?.servers
        }
        _ = try await text(Helper().start(.up(name, port: nil, localServers: true)))
        let allowed = try await servers()
        XCTAssertEqual(allowed, .on)
        _ = try await text(Helper().start(.localServers(name, on: false)))
        let refused = try await servers()
        XCTAssertEqual(refused, .off)
        _ = try await text(Helper().start(.remove(name)))
    }

    // The helper reads on only then, so ten thousand lines of logs don't pile up in the app.
    func testTheHelperHearsThatLinesWereTakenOnceTheyWereUsed() async throws {
        let (output, sink) = AsyncThrowingStream.makeStream(of: LocalPiece.self)
        let taken = OSAllocatedUnfairLock(initialState: false)
        Ear(sink: sink).received(Data("a line".utf8)) { taken.withLock { $0 = true } }
        sink.finish()
        for try await piece in output {
            XCTAssertFalse(taken.withLock { $0 })
            piece.used()
        }
        XCTAssertTrue(taken.withLock { $0 })
    }

    // Closing the window or quitting has to end them at once: the helper goes with the app, and Docker would follow them forever.
    func testLogsEndAtOnce() async throws {
        let run = Helper().start(.logs(try XCTUnwrap(InstallName("apptest-logs"))))
        var asked: ContinuousClock.Instant?
        for try await piece in run.output {
            if asked == nil {
                asked = .now
                run.cancel()
            }
            piece.used()
        }
        XCTAssertLessThan(try XCTUnwrap(asked).duration(to: .now), .seconds(4))
    }

    func testCancellingEndsTheCommandWithItsLastWord() async throws {
        let name = try XCTUnwrap(InstallName("apptest-cancel"))
        let run = Helper().start(.up(name, port: nil))
        var all = ""
        for try await piece in run.output {
            all += String(decoding: piece.lines, as: UTF8.self)
            if all.contains(#""step":"images""#) { run.cancel() }
            piece.used()
        }
        XCTAssertTrue(all.contains(#""reason":"cancelled""#), all)
        XCTAssertFalse(all.contains(#""event":"done""#), all)
    }
}

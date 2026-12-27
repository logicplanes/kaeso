import AppKit
import XCTest
@testable import Kaeso

@MainActor
final class LogsWindowTests: XCTestCase {
    private let directed = DirectedCommands()
    private lazy var windows = LogWindows(host: LocalHost(commands: directed.commands))

    private func until(_ what: String, _ condition: () -> Bool) async {
        for _ in 0..<10_000 where !condition() { try? await Task.sleep(for: .milliseconds(1)) }
        XCTAssertTrue(condition(), what)
    }

    private func line(_ number: Int) -> String {
        #"{"event":"log","service":"\#(number % 2 == 0 ? "caddy" : "gateway")","line":"line \#(number)"}"#
    }

    private func text(_ window: LogsWindowController) -> [String] {
        func find(_ view: NSView) -> NSTextView? { view as? NSTextView ?? view.subviews.lazy.compactMap(find).first }
        return window.window?.contentView.flatMap(find)?.string.split(separator: "\n").map { String($0.split(separator: "\t").last ?? "") } ?? []
    }

    func testTheOldestLinesGoInOneBlock() async throws {
        let window = windows.window(of: .usual, called: "Local")
        defer { window.close() }
        window.add((1...20_000).compactMap { LogLine(Data(line($0).utf8)) })
        XCTAssertEqual(text(window).count, 20_000)
        window.add([try XCTUnwrap(LogLine(Data(line(20_001).utf8)))])
        XCTAssertEqual(text(window).count, 15_000)
        XCTAssertEqual([text(window).first, text(window).last], ["line 5002", "line 20001"])
        window.add([try XCTUnwrap(LogLine(Data(line(20_002).utf8)))])
        XCTAssertEqual([text(window).first, text(window).last], ["line 5002", "line 20002"], "not with every piece")
        XCTAssertEqual(window.window?.subtitle, "15,001 lines")
    }

    func testLinesAreUsedBeforeMoreIsAskedFor() async {
        let window = windows.window(of: .usual, called: "Local")
        defer { window.close() }
        await until("it asks for the logs") { directed.requests == [.logs(.usual)] }
        XCTAssertEqual(directed.used.withLock { $0 }, 0)
        directed.say(line: line(1))
        await until("the line is used") { directed.used.withLock { $0 } == 1 }
        XCTAssertEqual(text(window), ["line 1"])
    }

    func testLogsThatEndedAreAskedForAgain() async {
        let first = windows.window(of: .usual, called: "Local")
        await until("it asks for the logs") { directed.requests.count == 1 }
        XCTAssertIdentical(windows.window(of: .usual, called: "Local"), first)
        directed.end()
        await until("they end") { first.hasEnded }
        let second = windows.window(of: .usual, called: "Local")
        defer { second.close() }
        XCTAssertNotIdentical(second, first)
        await until("it asks again") { directed.requests.count == 2 }
        XCTAssertIdentical(windows.window(of: .usual, called: "Local"), second)
    }

    // Without it the sandbox gives the app no panel to save with.
    func testTheAppMaySaveWhereSomeoneChooses() throws {
        let task = try XCTUnwrap(SecTaskCreateFromSelf(nil))
        XCTAssertEqual(SecTaskCopyValueForEntitlement(task, "com.apple.security.files.user-selected.read-write" as CFString, nil) as? Bool, true)
    }
}

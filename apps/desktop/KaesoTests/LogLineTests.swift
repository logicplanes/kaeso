import XCTest
@testable import Kaeso

final class LogLineTests: XCTestCase {
    private func line(_ text: String, service: String = "gateway") throws -> LogLine {
        let data = try JSONSerialization.data(withJSONObject: ["service": service, "line": text])
        return try XCTUnwrap(LogLine(data, zone: TimeZone(secondsFromGMT: 3600)!))
    }

    func testAServicesJSONReadsMessageFirst() throws {
        let read = try line(#"2026-12-27T17:09:02.123456789Z {"timestamp":"2026-12-27T17:09:02Z","level":"WARN","message":"a provider answered slowly","seconds":14,"target":"kaeso_server"}"#)
        XCTAssertEqual(read.time, "18:09:02")
        XCTAssertEqual(read.service, "gateway")
        XCTAssertEqual(read.text, "WARN  a provider answered slowly  seconds=14")
        XCTAssertEqual(read.level, .warning)
        XCTAssertTrue(read.raw.contains(#""seconds":14"#))
    }

    func testAListStaysOnItsLine() throws {
        let read = try line(#"2026-12-27T17:09:02.1Z {"level":"info","msg":"server running","name":"srv0","protocols":["h1","h2"],"tls":{"on":false}}"#, service: "caddy")
        XCTAssertEqual(read.text, #"server running  name=srv0  protocols=["h1","h2"]  tls={"on":false}"#)
    }

    func testPlainTextStaysAsItIs() throws {
        let read = try line("2026-12-27T23:30:00.5Z \u{1B}[31mFATAL\u{1B}[0m:  the role doesn't exist", service: "postgres")
        XCTAssertEqual(read.time, "00:30:00")
        XCTAssertEqual(read.text, "FATAL:  the role doesn't exist")
        XCTAssertEqual(read.level, .error)
        XCTAssertEqual(try line("no time in front").text, "no time in front")
        XCTAssertEqual(try line("no time in front").time, "")
    }

    func testALevelInPlainTextIsAWordOfItsOwn() throws {
        let levels: [(String, LogLine.Level)] = [
            ("ERROR: relation missing", .error), ("[ERROR] no space left", .error), ("CRITICAL", .error), ("a PANIC, at last", .error),
            ("WARNING: slow disk", .warning), ("level=WARN slow", .warning), ("WARN before an ERROR", .error),
            ("0 ERRORS found", .plain), ("WARNINGS are off", .plain), ("TERROR", .plain), ("an error in lower case", .plain), ("LOG:  ready", .plain),
        ]
        for (text, level) in levels { XCTAssertEqual(try line(text).level, level, text) }
    }

    func testALevelInJSONIsReadInAnyCase() throws {
        let levels: [(String, LogLine.Level)] = [
            ("error", .error), ("ERROR", .error), ("fatal", .error), ("Panic", .error), ("critical", .error),
            ("warn", .warning), ("Warning", .warning), ("info", .plain), ("errors", .plain), ("debug", .plain),
        ]
        for (name, level) in levels { XCTAssertEqual(try line(#"{"level":"\#(name)","msg":"done"}"#).level, level, name) }
        XCTAssertEqual(try line(#"{"level":"info","msg":"ERROR is only a word here"}"#).level, .plain)
        XCTAssertEqual(try line(#"{"msg":"no level"}"#).level, .plain)
    }

    func testAColourInTheMiddleOfAWordLeavesTheWord() throws {
        let read = try line("ER\u{1B}[1;31mROR\u{1B}[0m: out of \u{1B}[4mmem\u{1B}[24mory")
        XCTAssertEqual(read.text, "ERROR: out of memory")
        XCTAssertEqual(read.level, .error)
        XCTAssertTrue(read.raw.contains("\u{1B}"))
    }

    func testWhatIsNoLineIsSkipped() {
        XCTAssertNil(LogLine(Data("not json".utf8)))
        XCTAssertNil(LogLine(Data(#"{"service":"gateway"}"#.utf8)))
    }

    func testTenThousandLinesReadQuickly() throws {
        let data = try JSONSerialization.data(withJSONObject: ["service": "gateway", "line": #"2026-12-27T17:09:02.123456789Z {"level":"INFO","message":"listening","address":"0.0.0.0:8080"}"#])
        let start = ContinuousClock.now
        for _ in 0..<10_000 { XCTAssertNotNil(LogLine(data)) }
        XCTAssertLessThan(ContinuousClock.now - start, .seconds(5))
    }
}

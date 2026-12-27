import XCTest
@testable import Kaeso

final class RemainingTimeTests: XCTestCase {
    private let start = ContinuousClock.now
    private var time = RemainingTime()
    private var second = 0.0
    private var done: Int64 = 0
    private let total: Int64 = 600_000_000

    private var now: ContinuousClock.Instant { start + .seconds(second) }

    // Four lines a second, as the command sends them at most; what each second says.
    private func load(megabytes speed: Double, for seconds: Int, of total: Int64? = nil) -> [RemainingTime.Guess?] {
        (0..<seconds).map { _ in
            for _ in 0..<4 {
                second += 0.25
                done += Int64(speed * 250_000)
                time.take(LocalAmount(done: done, total: total ?? self.total, unit: .bytes), at: now)
            }
            return time.said(at: now)
        }
    }

    func testItSaysNothingUntilTheSpeedHasHeldForAFewSeconds() {
        let said = load(megabytes: 4, for: 10)
        XCTAssertEqual(said.prefix(5).compactMap { $0 }, [])
        XCTAssertEqual(said.last, .minutes(2))
    }

    func testItOnlyEverCountsDown() {
        var said: [RemainingTime.Guess] = []
        for speed in [4, 5, 3.4, 4.6, 3.8, 5, 4.2, 3.6, 4.8, 4, 4.4, 3.9, 4.1] { said += load(megabytes: speed, for: 10).compactMap { $0 } }
        let steps = said.reduce(into: [RemainingTime.Guess]()) { if $0.last != $1 { $0.append($1) } }
        XCTAssertEqual(steps, [.minutes(2), .minutes(1), .underAMinute])
    }

    func testABurstAtTheStartDoesNotCount() {
        _ = load(megabytes: 60, for: 2)
        XCTAssertEqual(load(megabytes: 4, for: 8).last, .minutes(2))
    }

    func testAFallingSpeedIsNoGuess() {
        XCTAssertEqual(load(megabytes: 20, for: 8).last, .underAMinute)
        let slow = load(megabytes: 0.5, for: 40).reduce(into: [RemainingTime.Guess?]()) { if $0.last != $1 { $0.append($1) } }
        XCTAssertEqual(slow, [.underAMinute, nil, .minutes(15)])
    }

    func testAGrowingSizeStartsAfresh() {
        _ = load(megabytes: 4, for: 10)
        XCTAssertNil(load(megabytes: 4, for: 1, of: 900_000_000)[0])
    }

    func testNothingIsSaidWhileNothingArrives() {
        XCTAssertNotNil(load(megabytes: 4, for: 10).last ?? nil)
        XCTAssertNotNil(time.said(at: now + .seconds(4)))
        XCTAssertNil(time.said(at: now + .seconds(5)))
        second += 30
        XCTAssertNil(load(megabytes: 4, for: 1)[0])
    }

    func testPartsAndAWholeDownloadHaveNoTime() {
        _ = load(megabytes: 4, for: 10)
        time.take(LocalAmount(done: total, total: total, unit: .bytes), at: now)
        XCTAssertNil(time.said(at: now))
        for step in 1...60 { time.take(LocalAmount(done: Int64(step), total: 100, unit: .images), at: now + .seconds(step)) }
        XCTAssertNil(time.said(at: now + .seconds(60)))
    }

    func testTheWordsAreRound() {
        let expected: [(Double, RemainingTime.Guess)] = [
            (3, .underAMinute), (44, .underAMinute), (46, .minutes(1)), (89, .minutes(1)), (91, .minutes(2)), (600, .minutes(10)),
            (700, .minutes(10)), (800, .minutes(15)), (3400, .minutes(55)), (3500, .overAnHour), (90_000, .overAnHour),
        ]
        for (seconds, guess) in expected { XCTAssertEqual(RemainingTime.Guess(seconds), guess, "\(seconds)") }
    }
}

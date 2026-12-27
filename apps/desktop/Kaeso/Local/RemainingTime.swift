import Foundation

// How long a download still takes, as far as that can honestly be said: only once its speed has held for a few seconds, in the
// steps people think in, and never more than was said before. When the speed breaks down it says nothing until it holds again.
struct RemainingTime: Equatable, Sendable {
    typealias Instant = ContinuousClock.Instant

    enum Guess: Equatable, Sendable {
        case underAMinute
        case minutes(Int)
        case overAnHour

        init(_ seconds: Double) {
            switch seconds {
            case ..<45: self = .underAMinute
            case ..<630: self = .minutes(max(1, Int((seconds / 60).rounded())))
            case ..<3450: self = .minutes(Int((seconds / 300).rounded()) * 5)
            default: self = .overAnHour
            }
        }

        // The longest time a person would still call by these words.
        var limit: Double {
            switch self {
            case .underAMinute: 60
            case .minutes(let minutes): Double(minutes) * 60 * 1.6
            case .overAnHour: .infinity
            }
        }
    }

    private struct Sample: Equatable, Sendable {
        var at: Instant
        var done: Int64
    }

    static let holds: Duration = .seconds(6)
    private static let remembers: Duration = .seconds(24)
    private static let patience: Duration = .seconds(5)

    private var samples: [Sample] = []
    private var total: Int64 = 0
    private var guess: Guess?
    private var least = Double.infinity
    private var tooLowSince: Instant?

    mutating func take(_ amount: LocalAmount?, at now: Instant) {
        guard let amount, amount.unit == .bytes, !amount.isWhole else { return self = RemainingTime() }
        // Docker learns the size of a layer only when it begins with it, and each one moves the end.
        let isTheSame = amount.total == total && (samples.last.map { amount.done >= $0.done && now - $0.at < Self.patience } ?? true)
        if !isTheSame { self = RemainingTime() }
        total = amount.total
        samples.append(Sample(at: now, done: amount.done))
        while samples.count > 2, now - samples[1].at >= Self.remembers { samples.removeFirst() }
        guard let recent else { return }
        let steady = steady
        let seconds = Double(amount.total - amount.done) / (steady ?? recent)
        if let guess, seconds > guess.limit {
            guard let since = tooLowSince else { return tooLowSince = now }
            if now - since >= Self.patience { self = RemainingTime() }
            return
        }
        tooLowSince = nil
        guard steady != nil, seconds < least else { return }
        least = seconds
        guess = Guess(seconds)
    }

    // Nothing while nothing arrives, which no line of the command tells.
    func said(at now: Instant) -> Guess? {
        guard let last = samples.last, now - last.at < Self.patience else { return nil }
        return guess
    }

    private var recent: Double? {
        guard let last = samples.last, let first = samples.last(where: { last.at - $0.at >= Self.holds }) else { return nil }
        return Self.speed(first, last)
    }

    // The speed at the end of the longest time in which it was about the same early and late, so a burst at the start doesn't count.
    private var steady: Double? {
        guard let last = samples.last else { return nil }
        for (index, first) in samples.enumerated() {
            let time = last.at - first.at
            guard time >= Self.holds else { return nil }
            guard let turn = samples[index...].first(where: { $0.at - first.at >= time / 2 }),
                  let early = Self.speed(first, turn), let late = Self.speed(turn, last)
            else { continue }
            if max(early, late) <= 1.5 * min(early, late) { return late }
        }
        return nil
    }

    private static func speed(_ from: Sample, _ to: Sample) -> Double? {
        let time = (to.at - from.at) / .seconds(1)
        guard time > 0 else { return nil }
        return Double(to.done - from.done) / time
    }
}

import Foundation

// What the app is doing with one install, as far as the command has told.
struct LocalWork: Equatable, Sendable {
    // `open` starts one that runs already, for its setup link.
    enum Kind: Equatable, Sendable { case setUp, start, open, stop, restart, update, remove }
    enum StepState: Equatable, Sendable { case waiting, running, done }

    struct Line: Equatable, Sendable {
        var step: LocalStep
        var state: StepState
    }

    let kind: Kind
    let name: InstallName
    // The app began it by itself, so nobody waits for it.
    var isAutomatic = false
    private(set) var lines: [Line] = []
    private(set) var amount: LocalAmount?
    private(set) var remaining = RemainingTime()
    private(set) var engine: DockerEngine?
    private(set) var hasLittleMemory = false
    var cancelling = false

    init(_ kind: Kind, _ name: InstallName) {
        self.kind = kind
        self.name = name
    }

    var step: LocalStep? { lines.last { $0.state == .running }?.step }

    // Something is downloaded, so it takes minutes and shows its steps.
    var isLong: Bool { lines.contains { $0.step == .images } }

    // What a person waits minutes for: a set-up from its first moment, anything else once it downloads.
    var isWaitedFor: Bool { kind == .setUp || isLong }

    var isStartingDocker: Bool { engine != nil && step == .docker }

    mutating func take(_ event: LocalEvent, at now: ContinuousClock.Instant) {
        switch event {
        case .hello(let steps):
            lines = steps.map { Line(step: $0, state: .waiting) }
        case .running(let step, let amount):
            set(step, .running)
            self.amount = amount
            remaining.take(step == .images ? amount : nil, at: now)
        case .finished(let step):
            set(step, .done)
            amount = nil
            remaining.take(nil, at: now)
        case .note(let note):
            if note.reason == "docker_stopped" { engine = note.engine ?? .engine }
            if note.reason == "memory_low" { hasLittleMemory = true }
        case .done, .failed:
            break
        }
    }

    // A step the command didn't announce takes its place after the one it comes after.
    private mutating func set(_ step: LocalStep, _ state: StepState) {
        if let index = lines.firstIndex(where: { $0.step == step }) {
            lines[index].state = state
        } else {
            let after = lines.lastIndex { $0.state != .waiting }.map { $0 + 1 } ?? 0
            lines.insert(Line(step: step, state: state), at: after)
        }
    }
}

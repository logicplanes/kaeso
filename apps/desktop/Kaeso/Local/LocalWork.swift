import Foundation

// What the app is doing with one install, as far as the command has told.
struct LocalWork: Equatable, Sendable {
    // `open` starts one that runs already, for its setup link.
    enum Kind: Equatable, Sendable { case setUp, start, open, stop, restart, update, servers(on: Bool), remove }
    enum StepState: Equatable, Sendable { case waiting, running, done }

    struct Line: Equatable, Sendable {
        var step: LocalStep
        var state: StepState
    }

    let kind: Kind
    let name: InstallName
    // The app began it by itself, so nobody waits for it.
    var isAutomatic = false
    // Which install a deletion was agreed to for.
    var install: LocalInstall?
    private(set) var lines: [Line] = []
    private(set) var amount: LocalAmount?
    private(set) var remaining = RemainingTime()
    private(set) var engine: DockerEngine?
    private(set) var hasLittleMemory = false
    // What somebody chose about the servers on this Mac, which the next try needs again.
    var localServers = false
    // It goes on without the servers on this Mac, which somebody had allowed it.
    private(set) var serversStayApart = false
    // The choice about them is saved, and the gateway may still run with the one before.
    private(set) var serversNotInEffect = false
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

    // Nothing of an install has changed yet: Docker starts, or the release is looked for and downloaded.
    var isFetching: Bool {
        !lines.contains { line in
            switch line.step {
            case .docker, .release: false
            case .images: line.state == .done
            default: line.state != .waiting
            }
        }
    }

    // Containers of it started, so its keys and its port are settled.
    var hasRun: Bool { lines.contains { [.databases, .gateway, .answer].contains($0.step) && $0.state != .waiting } }

    // Whether it can end at any moment and go on from there. A start that downloads nothing is over in seconds instead.
    var goesOnLater: Bool {
        switch kind {
        case .setUp: true
        case .update: isFetching
        case .start, .open: isLong && isFetching
        case .stop, .restart, .servers, .remove: false
        }
    }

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
            if note.reason == "local_servers_unreachable" { serversStayApart = true }
            if note.reason == "local_servers_not_in_effect" { serversNotInEffect = true }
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

import Foundation
import Network

@MainActor
final class NetworkMonitor {
    static let shared = NetworkMonitor()

    struct State: Equatable, Sendable {
        var online: Bool
        var interfaces: [String]
    }

    private(set) var state = State(online: true, interfaces: [])
    private var handlers: [UUID: (State) -> Void] = [:]
    private var watching: Task<Void, Never>?

    private init() {
        watching = Task { [weak self] in
            for await path in NWPathMonitor() {
                self?.update(State(online: path.status == .satisfied, interfaces: path.availableInterfaces.map(\.name)))
            }
        }
    }

    // A page waiting for the network retries when the Mac comes back online or moves to another network, such as from a
    // captive Wi-Fi to the wired one; a path update that changes nothing doesn't count.
    nonisolated static func cameBack(from old: State, to new: State) -> Bool {
        new.online && (!old.online || old.interfaces != new.interfaces)
    }

    func observe(_ handler: @escaping (State) -> Void) -> Observation {
        let id = UUID()
        handlers[id] = handler
        return Observation { [weak self] in self?.handlers[id] = nil }
    }

    private func update(_ next: State) {
        let previous = state
        state = next
        guard Self.cameBack(from: previous, to: next) else { return }
        handlers.values.forEach { $0(next) }
    }

    @MainActor
    final class Observation {
        private var cancel: (() -> Void)?

        init(cancel: @escaping () -> Void) {
            self.cancel = cancel
        }

        func invalidate() {
            cancel?()
            cancel = nil
        }
    }
}

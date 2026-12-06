import Foundation

// How an instance's page looked when the app last showed it, so the next launch draws the same sidebar, card and colors
// before the console has loaded instead of an empty window.
struct PageSnapshot: Codable, Equatable, Sendable {
    var console: Bool
    var sidebarWidth: Double
    var collapsed: Bool
    var panel: String?
    var theme: String?
}

@MainActor
final class PageMemory {
    private let defaults: UserDefaults

    init(defaults: UserDefaults = .standard) {
        self.defaults = defaults
    }

    private static func key(_ id: UUID) -> String { "page.\(id.uuidString)" }

    subscript(id: UUID) -> PageSnapshot? {
        defaults.data(forKey: Self.key(id)).flatMap { try? JSONDecoder().decode(PageSnapshot.self, from: $0) }
    }

    func remember(_ snapshot: PageSnapshot, for id: UUID) {
        guard self[id] != snapshot, let data = try? JSONEncoder().encode(snapshot) else { return }
        defaults.set(data, forKey: Self.key(id))
    }

    func forget(_ id: UUID) {
        defaults.removeObject(forKey: Self.key(id))
    }
}

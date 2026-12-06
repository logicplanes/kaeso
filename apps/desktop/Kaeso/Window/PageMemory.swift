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
        defaults.removeObject(forKey: Self.relaunchKey(id))
    }

    private static func relaunchKey(_ id: UUID) -> String { "page.relaunch.\(id.uuidString)" }

    // The page an instance showed when an update relaunched the app; it opens there once, on the next launch.
    func rememberRelaunch(at url: URL, for id: UUID) {
        defaults.set(url.absoluteString, forKey: Self.relaunchKey(id))
    }

    func takeRelaunch(for id: UUID) -> URL? {
        let url = defaults.string(forKey: Self.relaunchKey(id)).flatMap(URL.init(string:))
        defaults.removeObject(forKey: Self.relaunchKey(id))
        return url
    }
}

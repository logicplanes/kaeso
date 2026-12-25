import AppKit

// How an instance's page looked when the app last showed it, so the next launch draws the same sidebar and colors
// before the console has loaded instead of an empty window.
struct PageSnapshot: Codable, Equatable, Sendable {
    var console: Bool
    var sidebarWidth: Double
    var collapsed: Bool
    // Of the instance's console when it last showed a sidebar, kept while a page without one shows.
    var rail: Bool?
    var panel: String?
    var theme: String?

    // A look from before the app knew of rails shows a console from before them.
    var withoutRail: Bool { rail.map { !$0 } ?? console }

    // The Mac may have changed between light and dark since the console drew this panel.
    var panelColor: NSColor? {
        guard let panel = CSSColor.parse(panel) else { return nil }
        let dark = panel.brightnessComponent < 0.5
        return NSColor(name: nil) { appearance in
            (appearance.bestMatch(from: [.aqua, .darkAqua]) == .darkAqua) == dark ? panel : .textBackgroundColor
        }
    }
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
        if relaunchPage?[id.uuidString] != nil { forgetRelaunch() }
    }

    // Earlier versions kept each instance's tabs here, with the addresses and titles of the pages in them.
    func forgetTabs() {
        for key in defaults.dictionaryRepresentation().keys where key.hasPrefix("tabs.") && UUID(uuidString: String(key.dropFirst(5))) != nil {
            defaults.removeObject(forKey: key)
        }
    }

    private static let relaunchKey = "page.relaunch"

    private var relaunchPage: [String: String]? {
        defaults.dictionary(forKey: Self.relaunchKey) as? [String: String]
    }

    // Only the page in front comes back, so a relaunch keeps one.
    func rememberRelaunch(at url: URL, for id: UUID) {
        defaults.set([id.uuidString: url.absoluteString], forKey: Self.relaunchKey)
    }

    func takeRelaunch(for id: UUID) -> URL? {
        guard let address = relaunchPage?[id.uuidString] else { return nil }
        forgetRelaunch()
        return URL(string: address)
    }

    func forgetRelaunch() {
        defaults.removeObject(forKey: Self.relaunchKey)
    }
}

import Foundation

// The console draws a window's tabs and keeps each one's pages (apps/console/src/shell/tabs). The window keeps what the
// console last said about them: for its menus, its back and forward buttons and their lists, and to give them back to the
// console when the window opens again.
struct WindowTabs: Equatable, Sendable {
    struct Page: Equatable, Sendable, Codable {
        var url: String
        var title: String
    }

    struct Tab: Equatable, Sendable, Codable {
        var id: String
        var url: String
        var title: String
        var busy: Bool
        var scroll: Double
        var entries: [Page]
        var index: Int
        // The language of the title, so the console can tell a name from another language when it brings the tab back.
        var locale: String? = nil
    }

    var current: String
    var tabs: [Tab]
    var closed = 0
    var visited: [Page] = []

    // The console sends at most this much; more means a page that isn't the console.
    static let most = 500

    init(current: String, tabs: [Tab], closed: Int = 0, visited: [Page] = []) {
        self.current = current
        self.tabs = tabs
        self.closed = closed
        self.visited = visited
    }

    init?(_ body: [String: Any]) {
        guard let current = body["current"] as? String, let list = body["tabs"] as? [[String: Any]], !list.isEmpty, list.count <= Self.most else { return nil }
        let tabs = list.compactMap(Self.tab)
        guard tabs.count == list.count, tabs.contains(where: { $0.id == current }) else { return nil }
        self.current = current
        self.tabs = tabs
        closed = max(0, (body["closed"] as? NSNumber)?.intValue ?? 0)
        visited = ((body["visited"] as? [[String: Any]]) ?? []).prefix(Self.most).compactMap(Self.page)
    }

    private static func page(_ body: [String: Any]) -> Page? {
        guard let url = body["url"] as? String, url.hasPrefix("/"), !url.hasPrefix("//") else { return nil }
        return Page(url: url, title: body["title"] as? String ?? "")
    }

    private static func tab(_ body: [String: Any]) -> Tab? {
        guard let id = body["id"] as? String, !id.isEmpty, id.count <= 64,
              let url = body["url"] as? String, url.hasPrefix("/"), !url.hasPrefix("//") else { return nil }
        let entries = ((body["entries"] as? [[String: Any]]) ?? []).prefix(Self.most).compactMap(page)
        let index = (body["index"] as? NSNumber)?.intValue ?? 0
        guard !entries.isEmpty, entries.indices.contains(index) else { return nil }
        let scroll = (body["scroll"] as? NSNumber)?.doubleValue ?? 0
        let locale = (body["locale"] as? String).flatMap { $0.count <= 35 ? $0 : nil }
        return Tab(
            id: id,
            url: url,
            title: body["title"] as? String ?? "",
            busy: body["busy"] as? Bool ?? false,
            scroll: scroll.isFinite ? max(0, scroll) : 0,
            entries: entries,
            index: index,
            locale: locale
        )
    }

    var count: Int { tabs.count }
    var front: Tab? { tabs.first { $0.id == current } }
    var place: Int? { tabs.firstIndex { $0.id == current } }

    // The tab in front's pages behind it, the nearest first, and those ahead of it.
    var back: [Page] { front.map { Array($0.entries[..<$0.index].reversed()) } ?? [] }
    var forward: [Page] { front.map { Array($0.entries[($0.index + 1)...]) } ?? [] }

    // What the console takes back at start (`kaesoShell.tabs.saved`): the tabs, never whether one was busy.
    var saved: String {
        struct Saved: Encodable {
            var current: String
            var tabs: [Tab]
        }
        let calm = tabs.map { tab -> Tab in
            var tab = tab
            tab.busy = false
            return tab
        }
        guard let data = try? JSONEncoder().encode(Saved(current: current, tabs: calm)), let json = String(data: data, encoding: .utf8) else { return "null" }
        return json
    }
}

// What the console said last about each instance's tabs, kept across launches.
final class TabMemory {
    private let defaults: UserDefaults

    init(defaults: UserDefaults = .standard) {
        self.defaults = defaults
    }

    private static func key(_ id: UUID) -> String { "tabs.\(id.uuidString)" }

    subscript(id: UUID) -> WindowTabs? {
        guard let data = defaults.data(forKey: Self.key(id)),
              let body = try? JSONSerialization.jsonObject(with: data) as? [String: Any] else { return nil }
        return WindowTabs(body)
    }

    func remember(_ tabs: WindowTabs, for id: UUID) {
        guard let data = tabs.saved.data(using: .utf8) else { return }
        if defaults.data(forKey: Self.key(id)) != data { defaults.set(data, forKey: Self.key(id)) }
    }

    func forget(_ id: UUID) {
        defaults.removeObject(forKey: Self.key(id))
    }
}

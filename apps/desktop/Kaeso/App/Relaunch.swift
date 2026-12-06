import AppKit

// How the app looked when an update relaunched it, so it comes back the same instead of putting a window in front of a
// Mac nobody is at. The instance, its page and the window's frame come back from their own stores.
enum RelaunchLook: String, Codable, Sendable {
    case shown, minimized, closed, hidden

    @MainActor static func of(appHidden: Bool, window: NSWindow?) -> RelaunchLook {
        if appHidden { return .hidden }
        guard let window else { return .closed }
        if window.isMiniaturized { return .minimized }
        return window.isVisible ? .shown : .closed
    }
}

struct Relaunch: Codable, Equatable, Sendable {
    var look: RelaunchLook
    var at: Date

    private static let key = "relaunch"
    // An update that didn't relaunch the app leaves its note behind; a launch long after is someone opening the app, who
    // wants to see it.
    static let lasts: TimeInterval = 10 * 60

    static func remember(_ look: RelaunchLook, at now: Date, in defaults: UserDefaults) {
        guard let data = try? JSONEncoder().encode(Relaunch(look: look, at: now)) else { return }
        defaults.set(data, forKey: key)
    }

    static func take(at now: Date, from defaults: UserDefaults) -> RelaunchLook? {
        let saved = defaults.data(forKey: key).flatMap { try? JSONDecoder().decode(Relaunch.self, from: $0) }
        defaults.removeObject(forKey: key)
        guard let saved, now >= saved.at, now.timeIntervalSince(saved.at) <= lasts else { return nil }
        return saved.look
    }
}

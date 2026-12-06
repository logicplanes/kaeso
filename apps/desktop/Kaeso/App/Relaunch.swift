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
    // Sparkle opens the relaunched app in front of the app someone used last, which is where their next keystroke belongs.
    var front: String?

    private static let key = "relaunch"
    // An update that didn't relaunch the app leaves its note behind; a launch long after is someone opening the app, who
    // wants to see it.
    static let lasts: TimeInterval = 10 * 60

    static func remember(_ relaunch: Relaunch, in defaults: UserDefaults) {
        guard let data = try? JSONEncoder().encode(relaunch) else { return }
        defaults.set(data, forKey: key)
    }

    // A note is the relaunch's only while nobody has touched the Mac since it was written; anyone who did may have opened
    // the app themselves.
    static func take(at now: Date, idle: TimeInterval, from defaults: UserDefaults) -> Relaunch? {
        let saved = defaults.data(forKey: key).flatMap { try? JSONDecoder().decode(Relaunch.self, from: $0) }
        forget(in: defaults)
        guard let saved, now >= saved.at, now.timeIntervalSince(saved.at) <= lasts, idle >= now.timeIntervalSince(saved.at) else { return nil }
        return saved
    }

    static func forget(in defaults: UserDefaults) {
        defaults.removeObject(forKey: key)
    }

    // The same holds for the activation that comes with the launch: with no input since, it was Sparkle's, not someone's.
    static func isUntouched(since launch: Date, at now: Date, idle: TimeInterval) -> Bool {
        now >= launch && now.timeIntervalSince(launch) <= lasts && idle >= now.timeIntervalSince(launch)
    }
}

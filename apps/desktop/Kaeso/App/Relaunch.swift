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

    static func take(at now: Date, from defaults: UserDefaults) -> Relaunch? {
        let saved = defaults.data(forKey: key).flatMap { try? JSONDecoder().decode(Relaunch.self, from: $0) }
        forget(in: defaults)
        guard let saved, now >= saved.at, now.timeIntervalSince(saved.at) <= lasts else { return nil }
        return saved
    }

    static func forget(in defaults: UserDefaults) {
        defaults.removeObject(forKey: key)
    }

    // The page comes back on any launch soon after the note. How the app looked, and the activation that comes with the
    // launch, count only while nobody has touched the Mac since: anyone who did may have opened the app to see it.
    static func isUntouched(since moment: Date, at now: Date, idle: TimeInterval) -> Bool {
        now >= moment && now.timeIntervalSince(moment) <= lasts && idle >= now.timeIntervalSince(moment)
    }

    // The screen saver and the login window come in front of a Mac nobody is at, so the keyboard belongs to the app
    // before them; while the app itself was in use, to no other.
    static func lastUsed(after last: String?, activated bundleIdentifier: String?, regular: Bool, isSelf: Bool) -> String? {
        if isSelf { return nil }
        guard regular, let bundleIdentifier else { return last }
        return bundleIdentifier
    }
}

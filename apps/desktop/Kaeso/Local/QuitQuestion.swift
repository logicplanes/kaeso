import AppKit

// Without the app nothing goes on, so what is under way settles whether it may quit.
@MainActor
final class Quitting {
    private(set) var isUnderWay = false
    private let host: LocalHost
    private let agrees: (QuitQuestion) -> Bool

    init(host: LocalHost, agrees: @escaping (QuitQuestion) -> Bool) {
        self.host = host
        self.agrees = agrees
    }

    func answer(then reply: @escaping (Bool) -> Void) -> NSApplication.TerminateReply {
        // AppKit gets one reply for one wait. Asked again meanwhile, it goes on with the first.
        guard !isUnderWay else { return .terminateCancel }
        let works = host.works.values
        guard !works.isEmpty else { return .terminateNow }
        if let work = works.first(where: { $0.goesOnLater && !$0.isAutomatic }) {
            guard agrees(.ends(work)) else { return .terminateCancel }
        }
        isUnderWay = true
        Task {
            isUnderWay = await host.windUp { agrees(.late($0)) }
            reply(isUnderWay)
        }
        return .terminateLater
    }
}

enum QuitQuestion {
    case ends(LocalWork)
    // For what is waited for, once that takes too long.
    case late(LocalWork)

    var work: LocalWork {
        switch self {
        case .ends(let work), .late(let work): work
        }
    }

    @MainActor
    func alert(called title: String) -> NSAlert {
        switch self {
        case .ends(let work): Self.alert(for: work, called: title)
        case .late(let work): Self.alert(forLate: work, called: title)
        }
    }

    @MainActor
    private static func alert(for work: LocalWork, called title: String) -> NSAlert {
        let alert = NSAlert()
        switch work.kind {
        case .setUp:
            alert.messageText = String(localized: "Quit and stop setting up Kaeso?")
            alert.informativeText = String(localized: "What was downloaded stays, and setting up goes on from there next time.")
        case .update:
            alert.messageText = String(localized: "Quit and stop updating “\(title)”?")
            alert.informativeText = String(localized: "What was downloaded stays, and the update goes on from there next time.")
        default:
            alert.messageText = String(localized: "Quit and stop starting “\(title)”?")
            alert.informativeText = String(localized: "What was downloaded stays, and the start goes on from there next time.")
        }
        return withButtons(alert)
    }

    @MainActor
    private static func alert(forLate work: LocalWork, called title: String) -> NSAlert {
        let alert = NSAlert()
        alert.messageText = String(localized: "Quit although “\(title)” isn’t done yet?")
        alert.informativeText = switch work.kind {
        case .remove: String(localized: "A part of its data may stay on this Mac.")
        case .stop: String(localized: "It may go on running.")
        default: String(localized: "It may stay stopped until you start it again.")
        }
        return withButtons(alert)
    }

    @MainActor
    private static func withButtons(_ alert: NSAlert) -> NSAlert {
        alert.addButton(withTitle: String(localized: "Quit"))
        alert.addButton(withTitle: String(localized: "Cancel"))
        return alert
    }
}

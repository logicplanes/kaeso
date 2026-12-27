import AppKit

enum QuitQuestion {
    @MainActor
    static func alert(for work: LocalWork, called title: String) -> NSAlert {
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

    // For what is waited for, once that takes too long.
    @MainActor
    static func alert(forLate work: LocalWork, called title: String) -> NSAlert {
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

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
        alert.addButton(withTitle: String(localized: "Quit"))
        alert.addButton(withTitle: String(localized: "Cancel"))
        return alert
    }
}

import AppKit

// What it means that an install reaches the servers on this Mac, said before somebody allows it.
@MainActor
enum ServersQuestion {
    static var consequence: String {
        String(localized: "Its admins can then reach every server on this Mac, such as LM Studio or Ollama, also those that listen only on 127.0.0.1.")
    }

    static func alert(_ title: String, restarts: Bool) -> NSAlert {
        let alert = NSAlert()
        alert.messageText = String(localized: "Let “\(title)” reach servers on this Mac?")
        alert.informativeText = ([consequence] + (restarts ? [String(localized: "Kaeso restarts for this, and running requests end.")] : [])).joined(separator: "\n")
        alert.addButton(withTitle: String(localized: "Allow"))
        alert.addButton(withTitle: String(localized: "Cancel"))
        return alert
    }
}

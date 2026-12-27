import AppKit

// Asks for the install's name before its data goes for good, so no single click or key can do it.
@MainActor
final class DeletePrompt: NSObject, NSTextFieldDelegate {
    let alert = NSAlert()
    let field = NSTextField()
    private let answers: [String]

    init(_ title: String, name: InstallName) {
        answers = [title, name.text]
        super.init()
        alert.alertStyle = .warning
        alert.messageText = String(localized: "Delete “\(title)” from this Mac?")
        alert.informativeText = String(localized: "Its accounts, keys, settings and logs are deleted for good, and apps that use it stop working.")
        let delete = alert.addButton(withTitle: String(localized: "Delete"))
        delete.hasDestructiveAction = true
        delete.isEnabled = false
        alert.addButton(withTitle: String(localized: "Cancel"))
        let label = NSTextField(labelWithString: String(localized: "Type “\(title)” to confirm:"))
        label.font = .systemFont(ofSize: 12)
        label.frame = NSRect(x: -2, y: 32, width: 220, height: 18)
        field.frame = NSRect(x: 0, y: 0, width: 216, height: 26)
        field.delegate = self
        field.setAccessibilityLabel(label.stringValue)
        let box = NSView(frame: NSRect(x: 0, y: 0, width: 216, height: 54))
        for view in [label, field] {
            view.autoresizingMask = .width
            box.addSubview(view)
        }
        alert.accessoryView = box
        // An alert is as wide as its words need. The field takes the whole width between the edges its text stands at.
        alert.layout()
        box.setFrameSize(NSSize(width: max(216, (alert.window.contentView?.bounds.width ?? 0) - 44), height: 54))
        alert.window.initialFirstResponder = field
    }

    static func nothingDeleted(_ title: String) -> NSAlert {
        let alert = NSAlert()
        alert.messageText = String(localized: "“\(title)” wasn’t deleted")
        alert.informativeText = String(localized: "It changed while you were asked. Look at it again first.")
        alert.addButton(withTitle: String(localized: "OK"))
        return alert
    }

    func controlTextDidChange(_ notification: Notification) {
        alert.buttons[0].isEnabled = isConfirmed
    }

    // The list shows the name with a capital, the command writes it without; both mean the same install.
    private var isConfirmed: Bool {
        let typed = field.stringValue.trimmingCharacters(in: .whitespacesAndNewlines)
        return answers.contains { $0.compare(typed, options: [.caseInsensitive, .widthInsensitive]) == .orderedSame }
    }

    func ask(over window: NSWindow, then delete: @escaping @MainActor () -> Void) {
        // The alert's window doesn't keep its delegate; the closure does until it is answered.
        alert.beginSheetModal(for: window) { answer in
            MainActor.assumeIsolated {
                if answer == .alertFirstButtonReturn, self.isConfirmed { delete() }
            }
        }
    }
}

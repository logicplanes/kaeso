import AppKit
import WebKit

@MainActor
enum Dialogs {
    static func alert(_ message: String, in window: NSWindow?) async {
        let alert = NSAlert()
        alert.messageText = message
        alert.addButton(withTitle: String(localized: "OK"))
        _ = await present(alert, in: window)
    }

    static func confirm(_ message: String, in window: NSWindow?) async -> Bool {
        let alert = NSAlert()
        alert.messageText = message
        alert.addButton(withTitle: String(localized: "OK"))
        alert.addButton(withTitle: String(localized: "Cancel"))
        return await present(alert, in: window) == .alertFirstButtonReturn
    }

    // No button answers Return, so a page that asks again and again can't get an app opened by a held key; Escape cancels.
    static func confirmOpening(_ url: URL, in window: NSWindow?, asking: Asking = .shared) async -> Bool {
        guard asking.begin(window) else { return false }
        defer { asking.end(window) }
        let alert = NSAlert()
        alert.messageText = String(localized: "Open this address in another app?")
        alert.informativeText = url.absoluteString
        let open = alert.addButton(withTitle: String(localized: "Open"))
        let cancel = alert.addButton(withTitle: String(localized: "Cancel"))
        open.keyEquivalent = ""
        cancel.keyEquivalent = "\u{1b}"
        return await present(alert, in: window) == .alertFirstButtonReturn
    }

    static func prompt(_ message: String, defaultText: String?, in window: NSWindow?) async -> String? {
        let alert = NSAlert()
        alert.messageText = message
        let field = NSTextField(frame: NSRect(x: 0, y: 0, width: 260, height: 24))
        field.stringValue = defaultText ?? ""
        alert.accessoryView = field
        alert.addButton(withTitle: String(localized: "OK"))
        alert.addButton(withTitle: String(localized: "Cancel"))
        alert.window.initialFirstResponder = field
        return await present(alert, in: window) == .alertFirstButtonReturn ? field.stringValue : nil
    }

    static func open(_ parameters: WKOpenPanelParameters, in window: NSWindow?) async -> [URL]? {
        let panel = NSOpenPanel()
        panel.allowsMultipleSelection = parameters.allowsMultipleSelection
        panel.canChooseDirectories = parameters.allowsDirectories
        panel.canChooseFiles = true
        if let window {
            return await withCheckedContinuation { continuation in
                panel.beginSheetModal(for: window) { response in
                    continuation.resume(returning: response == .OK ? panel.urls : nil)
                }
            }
        }
        return panel.runModal() == .OK ? panel.urls : nil
    }

    static func present(_ alert: NSAlert, in window: NSWindow?) async -> NSApplication.ModalResponse {
        guard let window else { return alert.runModal() }
        return await withCheckedContinuation { continuation in
            alert.beginSheetModal(for: window) { continuation.resume(returning: $0) }
        }
    }
}

// A page that asks again and again would stack one sheet behind another; while a window shows one, further asks are dropped.
@MainActor
final class Asking {
    static let shared = Asking()
    private var windows: Set<ObjectIdentifier?> = []

    func begin(_ window: NSWindow?) -> Bool {
        windows.insert(window.map(ObjectIdentifier.init)).inserted
    }

    func end(_ window: NSWindow?) {
        windows.remove(window.map(ObjectIdentifier.init))
    }
}

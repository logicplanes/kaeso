import AppKit

// The window keeps one frame per arrangement of displays, as Safari does: undocking a laptop and docking it again puts the
// window back where it was on the big display instead of where it had to go on the small one.
enum WindowFrame {
    static let preferredSize = NSSize(width: 1320, height: 860)

    static func autosaveName(for screens: [NSRect]) -> String {
        let setup = screens
            .map { "\(Int($0.minX)),\(Int($0.minY)),\(Int($0.width))x\(Int($0.height))" }
            .sorted()
            .joined(separator: ";")
        return setup.isEmpty ? "Main" : "Main \(setup)"
    }

    static func initialFrame(in visible: NSRect) -> NSRect {
        let width = min(preferredSize.width, max(720, visible.width - 96))
        let height = min(preferredSize.height, max(520, visible.height - 64))
        let x = visible.midX - width / 2
        let y = visible.minY + (visible.height - height) * 0.6
        return NSRect(x: x.rounded(), y: y.rounded(), width: width, height: height)
    }

    static func fit(_ frame: NSRect, in visible: NSRect) -> NSRect {
        var fitted = frame
        fitted.size.width = min(frame.width, visible.width)
        fitted.size.height = min(frame.height, visible.height)
        fitted.origin.x = min(max(frame.minX, visible.minX), visible.maxX - fitted.width)
        fitted.origin.y = min(max(frame.minY, visible.minY), visible.maxY - fitted.height)
        return fitted
    }

    // A frame saved for a display that's gone could leave the window out of reach; a strip of its title bar must still show.
    static func isVisible(_ frame: NSRect, on screens: [NSRect]) -> Bool {
        let titlebar = NSRect(x: frame.minX, y: frame.maxY - 28, width: frame.width, height: 28)
        return screens.contains { screen in
            let shared = screen.intersection(titlebar)
            return !shared.isNull && shared.width >= 80 && shared.height >= 8
        }
    }
}

// The frame is kept under the key NSWindow's own autosave uses, but in defaults the app hands in, so tests never move
// the window of an installed copy.
@MainActor
final class WindowFrameKeeper: NSObject {
    private weak var window: NSWindow?
    private let defaults: UserDefaults
    private(set) var name = ""

    init(defaults: UserDefaults = .standard) {
        self.defaults = defaults
    }

    static func key(_ name: String) -> String { "NSWindow Frame \(name)" }

    func attach(to window: NSWindow) {
        self.window = window
        name = WindowFrame.autosaveName(for: NSScreen.screens.map(\.frame))
        // Versions before frames per display setup saved one frame under "Main"; it's where the window was last.
        let restored = restore(name) || restore("Main")
        let screens = NSScreen.screens.map(\.visibleFrame)
        if !restored || !WindowFrame.isVisible(window.frame, on: screens) {
            window.setFrame(WindowFrame.initialFrame(in: (NSScreen.main ?? NSScreen.screens.first)?.visibleFrame ?? .zero), display: false)
        } else if let screen = screens.first(where: { $0.intersects(window.frame) }) {
            let fitted = WindowFrame.fit(window.frame, in: screen)
            if fitted != window.frame { window.setFrame(fitted, display: false) }
        }
        let center = NotificationCenter.default
        center.addObserver(self, selector: #selector(moved(_:)), name: NSWindow.didMoveNotification, object: window)
        center.addObserver(self, selector: #selector(resized(_:)), name: NSWindow.didResizeNotification, object: window)
        center.addObserver(self, selector: #selector(moved(_:)), name: NSWindow.didEndLiveResizeNotification, object: window)
        center.addObserver(self, selector: #selector(screensChanged(_:)), name: NSApplication.didChangeScreenParametersNotification, object: nil)
    }

    // A full-screen window's frame is the display's, never one to come back to.
    func save() {
        guard let window, !window.styleMask.contains(.fullScreen) else { return }
        defaults.set(window.frameDescriptor, forKey: Self.key(name))
    }

    private func restore(_ name: String) -> Bool {
        guard let window, let saved = defaults.string(forKey: Self.key(name)), !saved.isEmpty else { return false }
        window.setFrame(from: saved)
        return true
    }

    @objc private func moved(_ notification: Notification) { save() }

    @objc private func resized(_ notification: Notification) {
        if window?.inLiveResize == false { save() }
    }

    @objc private func screensChanged(_ notification: Notification) {
        let next = WindowFrame.autosaveName(for: NSScreen.screens.map(\.frame))
        guard next != name else { return }
        name = next
        _ = restore(next)
        save()
    }
}

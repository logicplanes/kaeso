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

@MainActor
final class WindowFrameKeeper {
    private weak var window: NSWindow?
    private var observer: NSObjectProtocol?

    func attach(to window: NSWindow) {
        self.window = window
        let name = WindowFrame.autosaveName(for: NSScreen.screens.map(\.frame))
        // Versions before frames per display setup saved one frame under "Main"; it's where the window was last.
        let restored = window.setFrameUsingName(name) || window.setFrameUsingName("Main")
        let screens = NSScreen.screens.map(\.visibleFrame)
        if !restored || !WindowFrame.isVisible(window.frame, on: screens) {
            window.setFrame(WindowFrame.initialFrame(in: (NSScreen.main ?? NSScreen.screens.first)?.visibleFrame ?? .zero), display: false)
        } else if let screen = screens.first(where: { $0.intersects(window.frame) }) {
            let fitted = WindowFrame.fit(window.frame, in: screen)
            if fitted != window.frame { window.setFrame(fitted, display: false) }
        }
        window.setFrameAutosaveName(name)
        observer = NotificationCenter.default.addObserver(forName: NSApplication.didChangeScreenParametersNotification, object: nil, queue: .main) { [weak self] _ in
            MainActor.assumeIsolated { self?.screensChanged() }
        }
    }

    private func screensChanged() {
        guard let window else { return }
        let name = WindowFrame.autosaveName(for: NSScreen.screens.map(\.frame))
        guard name != window.frameAutosaveName else { return }
        window.setFrameAutosaveName("")
        _ = window.setFrameUsingName(name)
        window.setFrameAutosaveName(name)
    }
}

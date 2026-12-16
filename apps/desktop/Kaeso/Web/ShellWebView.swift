import AppKit
import WebKit

final class ShellWebView: WKWebView {
    private var lastMouseDown: NSEvent?
    var opensNextWindowInBrowser = false
    var opensNextWindowInTab = false
    var offersTabs = false

    override func mouseDown(with event: NSEvent) {
        lastMouseDown = event
        super.mouseDown(with: event)
    }

    // The page asks for a window drag on its own mouse-down, so the event is already WebKit's: the drag starts from it, and
    // WebKit is handed the mouse-up the window server keeps, or it would go on selecting text after the drag.
    func dragWindow() {
        guard let event = lastMouseDown, let window else { return }
        lastMouseDown = nil
        if event.clickCount == 2 {
            Self.performTitlebarDoubleClick(in: window)
            return
        }
        guard NSEvent.pressedMouseButtons & 1 == 1 else { return }
        window.performDrag(with: event)
        if let up = NSEvent.mouseEvent(
            with: .leftMouseUp,
            location: window.mouseLocationOutsideOfEventStream,
            modifierFlags: [],
            timestamp: ProcessInfo.processInfo.systemUptime,
            windowNumber: window.windowNumber,
            context: nil,
            eventNumber: event.eventNumber,
            clickCount: 1,
            pressure: 0
        ) {
            super.mouseUp(with: up)
        }
    }

    static func performTitlebarDoubleClick(in window: NSWindow) {
        switch UserDefaults.standard.string(forKey: "AppleActionOnDoubleClick") {
        case "Minimize": window.miniaturize(nil)
        case "None": break
        default: window.zoom(nil)
        }
    }
}

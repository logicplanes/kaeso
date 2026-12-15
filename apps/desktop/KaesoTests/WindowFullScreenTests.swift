import AppKit
import XCTest
@testable import Kaeso

// Full screen as a person takes it, through the green button and back, twice. AppKit lays the title bar out again after the
// window is back, on its next resize and when it becomes key, so the title bar is measured again a moment later: these waits
// are AppKit's own work running, not a clock.
@MainActor
final class WindowFullScreenTests: XCTestCase {
    private var harness: WindowHarness!

    override func setUp() async throws {
        guard ProcessInfo.processInfo.environment["KAESO_FULL_SCREEN_TESTS"] == "1" else {
            throw XCTSkip("Takes the screen into full screen: CI sets KAESO_FULL_SCREEN_TESTS=1, and so can a Mac nobody is using.")
        }
    }

    override func tearDown() async throws {
        if let window = harness?.window, window.styleMask.contains(.fullScreen) {
            window.toggleFullScreen(nil)
            harness.settle(seconds: 10) { !window.styleMask.contains(.fullScreen) }
        }
        await harness?.tearDown()
        harness = nil
    }

    private var window: NSWindow { harness.window }

    private func lights() -> [NSRect] {
        [NSWindow.ButtonType.closeButton, .miniaturizeButton, .zoomButton].compactMap { window.standardWindowButton($0) }.map { harness.fromTop($0) }
    }

    private func buttons() -> [NSRect] {
        [#selector(MainWindowController.toggleSidebar(_:)), #selector(MainWindowController.goBack(_:)), #selector(MainWindowController.goForward(_:))]
            .map { harness.titlebarButton($0) }
            .map { harness.fromTop($0.superview!, $0.alignmentRect(forFrame: $0.frame)) }
    }

    private func waitFor(_ name: Notification.Name, after action: () -> Void) -> Bool {
        let arrived = XCTNSNotificationExpectation(name: name, object: window)
        action()
        return XCTWaiter().wait(for: [arrived], timeout: 10) == .completed
    }

    private func letAppKitWork(seconds: TimeInterval) {
        harness.settle(seconds: seconds) { false }
        window.contentView?.layoutSubtreeIfNeeded()
    }

    func testTheGreenButtonThereAndBackTwiceLeavesTheTitleBarAsItWas() throws {
        // macOS brings a window that fills its screen back from full screen smaller, as it does a window tiled to fill it, so the
        // window leaves room on every side and comes back as it went: wide on a Mac's screen, narrow on CI's 1024-point one.
        let screen = try XCTUnwrap(NSScreen.main).visibleFrame.size
        harness = WindowHarness(style: .translucent, size: NSSize(width: min(1200, screen.width - 160), height: min(800, screen.height - 120)))
        harness.window.alphaValue = 1
        harness.show()
        NSApp.activate()
        letAppKitWork(seconds: 1)
        let frameBefore = window.frame
        let bar = harness.titlebar
        let lightsBefore = lights()
        let buttonsBefore = buttons()
        XCTAssertEqual(lightsBefore.count, 3)

        for trip in 1...2 {
            let green = try XCTUnwrap(window.standardWindowButton(.zoomButton))
            guard waitFor(NSWindow.didEnterFullScreenNotification, after: { green.performClick(nil) }) else {
                throw XCTSkip("This Mac session doesn't take a window into full screen.")
            }
            window.contentView?.layoutSubtreeIfNeeded()
            XCTAssertEqual(window.toolbar?.isVisible, true, "trip \(trip)")
            for button in buttons() {
                XCTAssertEqual(button.midY, bar.center, accuracy: 0.5, "trip \(trip), full screen")
            }

            // In full screen the green button stands in the toolbar AppKit hides with the menu bar; ⌃⌘F and View › Exit Full
            // Screen take this way out.
            XCTAssertTrue(waitFor(NSWindow.didExitFullScreenNotification) { window.toggleFullScreen(nil) }, "trip \(trip)")
            // Back and forward end where the sidebar's first row ends, which the page measures again once the window is back.
            harness.settle(seconds: 3) { buttons() == buttonsBefore }
            XCTAssertEqual(window.frame, frameBefore, "trip \(trip)")
            for delay in [0.0, 1, 2] {
                letAppKitWork(seconds: delay)
                let what = "trip \(trip), \(delay == 0 ? "once back" : "later")"
                XCTAssertEqual(harness.titlebar, bar, what)
                XCTAssertEqual(lights(), lightsBefore, what)
                XCTAssertEqual(buttons(), buttonsBefore, "\(what), screen \(window.screen?.frame.size ?? .zero), \(String(describing: harness.controller.currentPage?.shellFrame))")
            }
        }
    }
}

import AppKit
import SwiftUI
import XCTest
@testable import Kaeso

// The app's own pages in the main window, which never comes on screen here.
@MainActor
final class WindowLocalPageTests: XCTestCase {
    private let suite = DefaultsSuite()

    override func tearDown() async throws { suite.remove() }

    private func views<View: NSView>(_ type: View.Type, in root: NSView) -> [View] {
        root.subviews.flatMap { ([$0 as? View].compactMap { $0 }) + views(type, in: $0) }
    }

    func testAPageOfTheAppsOwnStandsInTheMiddleWithoutAConsolesButtons() throws {
        let store = InstanceStore(defaults: suite.defaults)
        let locals = LocalInstances(store: store, host: LocalHost(commands: DirectedCommands().commands, pause: { throw CancellationError() }))
        let controller = MainWindowController(store: store, appearance: AppearanceSettings(defaults: suite.defaults, reduceTransparency: { false }), defaults: suite.defaults)
        controller.locals = locals
        let window = try XCTUnwrap(controller.window)
        let root = try XCTUnwrap(window.contentView)
        let buttons = views(TitlebarButton.self, in: root)
        XCTAssertEqual(buttons.map(\.isHidden), [false, false, false])
        controller.show(.setUp)
        for size in [NSSize(width: 1100, height: 720), NSSize(width: 600, height: 460)] {
            window.setFrame(NSRect(origin: window.frame.origin, size: size), display: false)
            root.layoutSubtreeIfNeeded()
            let page = try XCTUnwrap(views(NSHostingView<LocalPage>.self, in: root).first)
            let card = page.convert(page.bounds, to: nil)
            XCTAssertEqual(card.minX, Card.inset)
            XCTAssertEqual(size.width - card.maxX, Card.inset)
            XCTAssertEqual(card.minY, Card.inset)
        }
        for _ in 0..<200 where buttons.contains(where: { !$0.isHidden }) { RunLoop.main.run(until: .now.addingTimeInterval(0.01)) }
        XCTAssertEqual(buttons.map(\.isHidden), [true, true, true])
        for action in [#selector(MainWindowController.toggleSidebar(_:)), #selector(MainWindowController.goBack(_:)), #selector(MainWindowController.goForward(_:))] {
            XCTAssertFalse(controller.validateMenuItem(NSMenuItem(title: "", action: action, keyEquivalent: "")))
        }
    }
}

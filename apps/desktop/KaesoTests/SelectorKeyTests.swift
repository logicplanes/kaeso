import AppKit
import SwiftUI
import XCTest
@testable import Kaeso

// The selector's keys, typed into its field as the window server delivers them.
@MainActor
final class SelectorKeyTests: XCTestCase {
    nonisolated private let suite = DefaultsSuite()
    private var controller: SelectorWindowController!
    private var model: SelectorModel!
    private var store: InstanceStore!
    private var opened: [UUID] = []

    nonisolated override func tearDown() {
        suite.remove()
        super.tearDown()
    }

    override func tearDown() async throws {
        controller?.window?.orderOut(nil)
        controller = nil
        try await super.tearDown()
    }

    private func makeSelector(instances count: Int) -> NSWindow {
        store = InstanceStore(defaults: suite.defaults)
        for index in 0..<count {
            store.add(url: URL(string: "https://kaeso-\(index).example.com")!, name: "Instance \(index + 1)")
        }
        model = SelectorModel(store: store, locals: LocalInstances(store: store, host: LocalHost(commands: NoCommands())))
        model.pointerLocation = { .zero }
        model.probe = InstanceProbe(session: ProbeURLProtocol.session(), timeout: 5)
        model.open = { [unowned self] in self.opened.append($0) }
        controller = SelectorWindowController(model: model, store: store)
        model.prepare(returnTo: nil)
        let window = controller.window!
        window.setFrameOrigin(NSPoint(x: -40_000, y: -40_000))
        window.orderFront(nil)
        settle { window.firstResponder is NSTextView }
        return window
    }

    private func settle(_ done: () -> Bool) {
        let deadline = Date.now.addingTimeInterval(3)
        while !done(), Date.now < deadline {
            controller.hostingView.layoutSubtreeIfNeeded()
            RunLoop.main.run(mode: .default, before: .now.addingTimeInterval(0.01))
        }
    }

    private func type(_ characters: String, _ modifiers: NSEvent.ModifierFlags = [], in window: NSWindow) {
        window.sendEvent(Keys.event(characters, modifiers, window: window))
    }

    private func id(_ index: Int) -> String { store.instances[index].id.uuidString }

    func testTheFieldHasTheKeyboardWhenThePanelOpens() {
        let window = makeSelector(instances: 3)
        XCTAssertTrue(window.firstResponder is NSTextView, "\(String(describing: window.firstResponder))")
    }

    func testTheArrowsMoveThroughTheListAndStopAtItsEnds() {
        let window = makeSelector(instances: 3)
        model.selection = id(0)
        type(Keys.down, in: window)
        XCTAssertEqual(model.selection, id(1))
        type(Keys.down, in: window)
        type(Keys.down, in: window)
        XCTAssertEqual(model.selection, id(2))
        type(Keys.up, in: window)
        XCTAssertEqual(model.selection, id(1))
        XCTAssertEqual(model.query, "")
    }

    func testReturnOpensTheChosenInstance() {
        let window = makeSelector(instances: 3)
        model.selection = id(0)
        type(Keys.down, in: window)
        type(Keys.enter, in: window)
        settle { !opened.isEmpty }
        XCTAssertEqual(opened, [store.instances[1].id])
    }

    func testEscapeClearsWhatWasTypedThenCloses() {
        let window = makeSelector(instances: 3)
        var dismissed = 0
        controller.onDismiss = { dismissed += 1 }
        model.query = "Instance 2"
        type(Keys.escape, in: window)
        XCTAssertEqual(model.query, "")
        XCTAssertTrue(controller.isShown)
        type(Keys.escape, in: window)
        XCTAssertFalse(controller.isShown)
        XCTAssertEqual(dismissed, 1)
    }

    func testCommandReturnAddsAnAddressNoKaesoAnswersAt() {
        let window = makeSelector(instances: 1)
        ProbeURLProtocol.answer(with: .status(200, "<html>Another app</html>"))
        model.query = "kaeso.example.org"
        type(Keys.enter, in: window)
        settle { model.problem != nil }
        XCTAssertEqual(model.problem, .notKaeso)
        // The app hands a shortcut with Command to the window's key equivalents before its first responder sees it.
        XCTAssertTrue(window.performKeyEquivalent(with: Keys.event(Keys.enter, [.command], window: window)))
        settle { store.instances.count == 2 }
        XCTAssertEqual(store.instances.last?.url, URL(string: "https://kaeso.example.org"))
    }
}

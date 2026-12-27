import AppKit
import SwiftUI
import XCTest
@testable import Kaeso

@MainActor
final class SelectorWindowTests: XCTestCase {
    nonisolated private let suite = DefaultsSuite()
    private var controllers: [SelectorWindowController] = []

    // Far from every screen, so the panel lays out and resizes like a shown one without appearing or animating.
    private let offScreen = NSPoint(x: -40_000, y: -40_000)

    nonisolated override func tearDown() {
        suite.remove()
        super.tearDown()
    }

    override func tearDown() async throws {
        for controller in controllers { controller.window?.orderOut(nil) }
        controllers = []
        try await super.tearDown()
    }

    private func makeSelector(instances count: Int) -> (SelectorWindowController, SelectorModel, InstanceStore) {
        let store = InstanceStore(defaults: suite.defaults)
        for index in 0..<count {
            store.add(url: url("https://kaeso-\(index).example.com"), name: "Instance \(index + 1)")
        }
        let model = SelectorModel(store: store, locals: LocalInstances(store: store, host: LocalHost(commands: NoCommands())))
        model.pointerLocation = { .zero }
        model.probe = InstanceProbe(session: ProbeURLProtocol.session(), timeout: 5)
        let controller = SelectorWindowController(model: model, store: store)
        controllers.append(controller)
        model.prepare(returnTo: nil)
        return (controller, model, store)
    }

    private func show(_ controller: SelectorWindowController) -> NSWindow {
        let window = controller.window!
        window.setFrameOrigin(offScreen)
        window.orderFront(nil)
        return window
    }

    // The height SwiftUI wants for the same state, measured by a hosting view of its own.
    private func contentHeight(_ model: SelectorModel, _ store: InstanceStore) -> CGFloat {
        let probe = NSHostingView(rootView: SelectorView(model: model, store: store, host: model.locals.host))
        return probe.fittingSize.height.rounded(.up)
    }

    private func expectedHeight(rows: Int, extra: CGFloat = 0) -> CGFloat {
        SelectorLayout.fieldHeight + 1 + SelectorLayout.listHeight(rows: rows) + extra + 1 + SelectorLayout.footerHeight
    }

    private func settle(_ controller: SelectorWindowController, until condition: () -> Bool) {
        let deadline = Date(timeIntervalSinceNow: 2)
        while !condition(), Date() < deadline {
            controller.hostingView.layoutSubtreeIfNeeded()
            RunLoop.main.run(mode: .default, before: Date(timeIntervalSinceNow: 0.01))
        }
    }

    private func assertFits(_ controller: SelectorWindowController, _ model: SelectorModel, _ store: InstanceStore, _ expected: CGFloat, file: StaticString = #filePath, line: UInt = #line) {
        let window = controller.window!
        settle(controller) { window.frame.height == expected && controller.contentHeight == expected }
        XCTAssertEqual(window.frame.height, expected, "window", file: file, line: line)
        XCTAssertEqual(contentHeight(model, store), expected, "SwiftUI content", file: file, line: line)
        XCTAssertEqual(controller.contentHeight, expected, "reported content", file: file, line: line)
        XCTAssertEqual(controller.hostingView.convert(controller.hostingView.bounds, to: nil), window.contentLayoutRect, "hosting view", file: file, line: line)
    }

    func testTheWindowFitsTheContentBeforeItIsShown() {
        let (controller, model, store) = makeSelector(instances: 3)
        assertFits(controller, model, store, expectedHeight(rows: 3))
        XCTAssertFalse(controller.isShown)
    }

    func testTheContentFillsThePanelAfterAResizeWasCutShort() {
        let (controller, model, store) = makeSelector(instances: 2)
        assertFits(controller, model, store, expectedHeight(rows: 2))
        controller.window!.contentView!.frame.size.height += 109
        store.add(url: url("https://kaeso-new.example.com"), name: "New")
        assertFits(controller, model, store, expectedHeight(rows: 3))
    }

    func testTheWindowFitsOneRow() {
        let (controller, model, store) = makeSelector(instances: 0)
        _ = show(controller)
        model.activate(.connect)
        XCTAssertEqual(model.rows, [.demo])
        assertFits(controller, model, store, expectedHeight(rows: 1, extra: SelectorLayout.welcomeHeight))
    }

    func testTheWindowFitsTheTwoWaysToBegin() {
        let (controller, model, store) = makeSelector(instances: 0)
        _ = show(controller)
        assertFits(controller, model, store, SelectorLayout.welcomeHeight + SelectorLayout.listHeight(rows: 2) + 1 + SelectorLayout.footerHeight)
    }

    func testTheWelcomeStaysWhileTheFirstAddressIsTypedAndLeavesWithTheFirstInstance() {
        let (controller, model, store) = makeSelector(instances: 0)
        _ = show(controller)
        model.activate(.connect)
        model.query = "kaeso.example.org"
        assertFits(controller, model, store, expectedHeight(rows: 1, extra: SelectorLayout.welcomeHeight))
        store.add(url: url("https://kaeso.example.org"), name: "Example")
        model.query = ""
        assertFits(controller, model, store, expectedHeight(rows: 1))
    }

    func testTheWindowFitsThreeRows() {
        let (controller, model, store) = makeSelector(instances: 3)
        _ = show(controller)
        assertFits(controller, model, store, expectedHeight(rows: 3))
    }

    func testTheWindowFitsNineRowsAndTheListScrolls() {
        let (controller, model, store) = makeSelector(instances: 9)
        _ = show(controller)
        assertFits(controller, model, store, expectedHeight(rows: 9))
        XCTAssertLessThan(SelectorLayout.listHeight(rows: 9), 9 * SelectorLayout.rowHeight)
        XCTAssertEqual(SelectorLayout.listHeight(rows: 9), SelectorLayout.listHeight(rows: 40))
    }

    func testTheWindowFitsNoMatchingRows() {
        let (controller, model, store) = makeSelector(instances: 3)
        _ = show(controller)
        model.query = "no such instance"
        XCTAssertEqual(model.rows, [])
        assertFits(controller, model, store, SelectorLayout.fieldHeight + 1 + SelectorLayout.emptyHeight + 1 + SelectorLayout.footerHeight)
    }

    func testTheWindowFitsTheProblemBar() async {
        let (controller, model, store) = makeSelector(instances: 3)
        _ = show(controller)
        model.query = "kaeso.example.org"
        assertFits(controller, model, store, expectedHeight(rows: 1))
        let withoutProblem = controller.window!.frame.height

        ProbeURLProtocol.answer(with: .status(404, ""))
        await model.verify(url("https://kaeso.example.org"))
        XCTAssertEqual(model.problem, .notKaeso)
        let height = contentHeight(model, store)
        XCTAssertGreaterThan(height, withoutProblem + 30)
        assertFits(controller, model, store, height)

        model.query = "kaeso.example.org "
        XCTAssertNil(model.problem)
        assertFits(controller, model, store, withoutProblem)
    }

    func testTheTopEdgeStaysWhileRowsComeAndGo() {
        let (controller, model, store) = makeSelector(instances: 3)
        let window = show(controller)
        assertFits(controller, model, store, expectedHeight(rows: 3))
        let top = window.frame.maxY
        let left = window.frame.minX

        model.query = "Instance 2"
        assertFits(controller, model, store, expectedHeight(rows: 1))
        XCTAssertEqual(window.frame.maxY, top)

        model.query = ""
        for index in 3..<9 { store.add(url: url("https://kaeso-\(index).example.com"), name: "Instance \(index + 1)") }
        assertFits(controller, model, store, expectedHeight(rows: 9))
        XCTAssertEqual(window.frame.maxY, top)

        model.query = "no such instance"
        assertFits(controller, model, store, SelectorLayout.fieldHeight + 1 + SelectorLayout.emptyHeight + 1 + SelectorLayout.footerHeight)
        XCTAssertEqual(window.frame.maxY, top)
        XCTAssertEqual(window.frame.minX, left)
        XCTAssertEqual(window.frame.width, SelectorLayout.width)
    }

    func testAResizeKeepsTheTopEdgeAndRoundsUp() {
        let frame = NSRect(x: 300, y: 500, width: SelectorLayout.width, height: 238)
        let taller = SelectorWindowController.frame(height: 420.3, keepingTopOf: frame)
        XCTAssertEqual(taller, NSRect(x: 300, y: 317, width: SelectorLayout.width, height: 421))
        let shorter = SelectorWindowController.frame(height: 154, keepingTopOf: taller)
        XCTAssertEqual(shorter.maxY, frame.maxY)
        XCTAssertEqual(shorter.height, 154)
    }

    // ⇧⌘O while it is open brings it forward and leaves its look, taken from the window it opened over.
    func testAskingForItAgainKeepsItsLook() throws {
        let (controller, _, _) = makeSelector(instances: 3)
        let window = try XCTUnwrap(controller.window)
        window.alphaValue = 0
        window.ignoresMouseEvents = true
        controller.bringForward = { $0.orderFront(nil) }
        defer { controller.hide() }
        for look in [NSAppearance.Name.darkAqua, .aqua] {
            controller.present(over: NSRect(x: 0, y: 0, width: 900, height: 600), look: NSAppearance(named: look))
            XCTAssertEqual(window.appearance?.name, look)
            controller.present(over: nil)
            XCTAssertEqual(window.appearance?.name, look)
            controller.hide()
        }
    }

    func testThePanelIsClippedToItsRoundedShape() throws {
        let (controller, _, _) = makeSelector(instances: 3)
        let window = try XCTUnwrap(controller.window)
        XCTAssertEqual(window.styleMask, [.borderless])
        XCTAssertFalse(window.isOpaque)
        XCTAssertEqual(window.backgroundColor, .clear)
        XCTAssertTrue(window.hasShadow)

        let panel = try XCTUnwrap(window.contentView)
        let layer = try XCTUnwrap(panel.layer)
        XCTAssertTrue(layer.masksToBounds)
        XCTAssertEqual(layer.cornerRadius, SelectorLayout.clipRadius)
        XCTAssertEqual(layer.cornerCurve, .circular)
        XCTAssertNil(layer.backgroundColor)
        XCTAssertEqual(panel.subviews.count, 1)

        let material = try XCTUnwrap(panel.subviews.first)
        XCTAssertEqual(material.frame, panel.bounds)
        XCTAssertEqual(material.autoresizingMask, [.width, .height])
        if #available(macOS 26.0, *) {
            let glass = try XCTUnwrap(material as? NSGlassEffectView)
            XCTAssertEqual(glass.cornerRadius, SelectorLayout.cornerRadius)
            XCTAssertEqual(glass.style, .regular)
            XCTAssertNil(glass.tintColor)
            XCTAssertTrue(glass.contentView === controller.hostingView)
        } else {
            let effect = try XCTUnwrap(material as? NSVisualEffectView)
            XCTAssertNotNil(effect.maskImage)
            XCTAssertTrue(controller.hostingView.isDescendant(of: effect))
        }
        XCTAssertNil(controller.hostingView.layer?.backgroundColor)
    }

    func testTheMaskIsRoundedWithStretchableCorners() throws {
        let radius = SelectorLayout.cornerRadius
        let mask = SelectorWindowController.roundedMask(radius: radius)
        XCTAssertEqual([mask.capInsets.top, mask.capInsets.left, mask.capInsets.bottom, mask.capInsets.right], [radius, radius, radius, radius])
        XCTAssertEqual(mask.resizingMode, .stretch)
        let bitmap = try XCTUnwrap(mask.cgImage(forProposedRect: nil, context: nil, hints: nil))
        let rep = NSBitmapImageRep(cgImage: bitmap)
        XCTAssertEqual(rep.colorAt(x: 0, y: 0)?.alphaComponent ?? 1, 0, accuracy: 0.01)
        XCTAssertEqual(rep.colorAt(x: rep.pixelsWide / 2, y: rep.pixelsHigh / 2)?.alphaComponent ?? 0, 1, accuracy: 0.01)
    }

    func testThePanelOpensInTheUpperPartOfTheInstanceWindow() {
        let screen = NSRect(x: 0, y: 0, width: 1512, height: 949)
        let window = NSRect(x: 100, y: 60, width: 1320, height: 860)
        let size = NSSize(width: SelectorLayout.width, height: 238)
        let origin = SelectorWindowController.origin(for: size, over: window, within: screen)
        XCTAssertEqual(origin.x, (window.midX - size.width / 2).rounded())
        XCTAssertEqual(origin.y + size.height, (window.maxY - window.height * 0.22).rounded())
    }

    func testAloneThePanelSitsInTheUpperThirdOfTheScreen() {
        let screen = NSRect(x: 0, y: 86, width: 1512, height: 863)
        let size = NSSize(width: SelectorLayout.width, height: 154)
        let origin = SelectorWindowController.origin(for: size, over: screen, within: screen)
        let top = origin.y + size.height
        XCTAssertGreaterThan(top, screen.maxY - screen.height / 3)
        XCTAssertLessThan(top, screen.maxY)
        XCTAssertEqual(origin.x + size.width / 2, screen.midX)
    }

    func testThePanelStaysOnScreenWithRoomToGrow() {
        let screen = NSRect(x: 0, y: 0, width: 1512, height: 949)
        let low = NSRect(x: 1300, y: 10, width: 600, height: 300)
        let size = NSSize(width: SelectorLayout.width, height: 154)
        let origin = SelectorWindowController.origin(for: size, over: low, within: screen)
        XCTAssertLessThanOrEqual(origin.x + size.width, screen.maxX - 8)
        XCTAssertGreaterThanOrEqual(origin.y + size.height - SelectorLayout.tallest, screen.minY + 8)

        let high = NSRect(x: -200, y: 900, width: 600, height: 300)
        let clamped = SelectorWindowController.origin(for: size, over: high, within: screen)
        XCTAssertGreaterThanOrEqual(clamped.x, screen.minX + 8)
        XCTAssertLessThanOrEqual(clamped.y + size.height, screen.maxY - 8)
    }

    func testEscapeClearsTheTextThenCloses() {
        let (controller, model, store) = makeSelector(instances: 3)
        let window = show(controller)
        var dismissed = 0
        controller.onDismiss = { dismissed += 1 }
        model.query = "Instance"

        window.cancelOperation(nil)
        XCTAssertEqual(model.query, "")
        XCTAssertTrue(controller.isShown)
        XCTAssertEqual(dismissed, 0)

        window.cancelOperation(nil)
        XCTAssertFalse(controller.isShown)
        XCTAssertEqual(dismissed, 1)
        XCTAssertEqual(store.instances.count, 3)
    }

    func testEscapeStopsACheckBeforeItClearsTheText() {
        let (controller, model, _) = makeSelector(instances: 1)
        let configuration = URLSessionConfiguration.ephemeral
        configuration.protocolClasses = [SilentURLProtocol.self]
        model.probe = InstanceProbe(session: URLSession(configuration: configuration), timeout: 60)
        let window = show(controller)
        model.query = "kaeso.example.org"
        model.activateSelection()
        settle(controller) { model.checking != nil }
        XCTAssertEqual(model.checking, url("https://kaeso.example.org"))

        window.cancelOperation(nil)
        XCTAssertNil(model.checking)
        XCTAssertEqual(model.query, "kaeso.example.org")
        XCTAssertTrue(controller.isShown)
    }

    func testCloseWindowHidesThePanel() {
        let (controller, _, _) = makeSelector(instances: 3)
        let window = show(controller)
        var dismissed = 0
        controller.onDismiss = { dismissed += 1 }
        window.performClose(nil)
        XCTAssertFalse(controller.isShown)
        XCTAssertEqual(dismissed, 1)
    }

    // On a screen the panel animates each change; one that comes while the last is still running has to win, or the
    // panel keeps the older height and cuts off the field or the footer.
    func testThePanelEndsAtTheLatestHeightWhenChangesOverlap() throws {
        let (controller, model, _) = makeSelector(instances: 3)
        let window = controller.window!
        let screen = try XCTUnwrap(NSScreen.main).visibleFrame
        window.alphaValue = 0
        window.ignoresMouseEvents = true
        window.setFrameOrigin(NSPoint(x: screen.midX - window.frame.width / 2, y: screen.midY))
        window.orderFront(nil)
        settle(controller) { window.frame.height == expectedHeight(rows: 3) }

        model.query = "Instance 2"
        settle(controller) { controller.contentHeight == expectedHeight(rows: 1) }
        model.query = ""
        settle(controller) { controller.contentHeight == expectedHeight(rows: 3) }
        let end = Date(timeIntervalSinceNow: 4 * SelectorWindowController.resizeDuration)
        while Date() < end { RunLoop.main.run(mode: .default, before: Date(timeIntervalSinceNow: 0.01)) }
        XCTAssertEqual(window.frame.height, expectedHeight(rows: 3))
    }
}

// An install that never answers, so a check stays running until it is stopped.
private final class SilentURLProtocol: URLProtocol, @unchecked Sendable {
    override class func canInit(with request: URLRequest) -> Bool { true }
    override class func canonicalRequest(for request: URLRequest) -> URLRequest { request }
    override func startLoading() {}
    override func stopLoading() {}
}

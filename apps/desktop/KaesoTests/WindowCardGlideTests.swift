import AppKit
import WebKit
import XCTest
@testable import Kaeso

final class CardGlideTests: XCTestCase {
    func testTheEdgeWaitsForThePageAndGoesOnTheSidebarsCurve() {
        let glide = CardGlide(from: 8, to: 52, announced: 100), leaves = 100 + CardGlide.lead
        XCTAssertEqual(CardGlide.duration, 0.32)
        XCTAssertEqual(glide.edge(at: 100), 8)
        XCTAssertEqual(glide.edge(at: leaves), 8)
        for (part, way) in [(0.1, 0.2698), (0.25, 0.7791), (0.5, 0.9548), (0.75, 0.9923), (0.9, 0.999)] {
            XCTAssertEqual(glide.edge(at: leaves + part * CardGlide.duration), 8 + 44 * way, accuracy: 0.01, "\(part)")
        }
        XCTAssertFalse(glide.isOver(at: leaves + 0.31))
        XCTAssertTrue(glide.isOver(at: leaves + 0.33))
        XCTAssertEqual(glide.edge(at: leaves + 0.33), 52)
    }

    @MainActor
    func testEveryPartIsCarriedFromWhereItStoodToWhereItIsLaidOut() throws {
        let glide = CardGlide(from: 52, to: 8, announced: CACurrentMediaTime())
        let start = { (layer: CALayer, path: String) throws -> CGFloat in
            let move = try XCTUnwrap(layer.animation(forKey: "card.\(path)") as? CABasicAnimation, path)
            XCTAssertTrue(move.isAdditive)
            XCTAssertEqual(move.duration, CardGlide.duration)
            XCTAssertEqual(move.fillMode, .backwards)
            return try XCTUnwrap(move.fromValue as? CGFloat) - XCTUnwrap(move.toValue as? CGFloat)
        }
        let card = CALayer()
        card.anchorPoint = .zero
        glide.carry(card, as: .card)
        XCTAssertEqual(try start(card, "position.x"), 44)
        XCTAssertEqual(try start(card, "bounds.size.width"), -44, "the right edge stands still")
        XCTAssertNil(card.animation(forKey: "card.bounds.origin.x"))

        let window = CALayer()
        glide.carry(window, as: .window)
        XCTAssertEqual(try start(window, "position.x"), 22, "half of the way around the layer's middle")
        XCTAssertEqual(try start(window, "bounds.origin.x"), 44, "what lies in it stands still")

        let words = CALayer()
        glide.carry(words, as: .words)
        glide.fade(words, from: 0, to: 1)
        XCTAssertEqual(try start(words, "position.x"), 22, "the card's middle goes half as far as its edge")
        XCTAssertEqual(words.animation(forKey: "card.opacity")?.duration, CardGlide.duration)
        glide.fade(words, from: 1, to: 0)
        XCTAssertEqual(try XCTUnwrap(words.animation(forKey: "card.opacity")).duration, CardGlide.duration / 3, accuracy: 0.001, "gone before the console's name stands there")
        CardGlide.stop(words)
        XCTAssertNil(words.animationKeys())
    }

    func testThePageHearsInItsOwnPixelsWhereTheCardWasAndWhenItLeft() throws {
        let glide = CardGlide(from: 78, to: 12, announced: 100)
        let event = ShellScript.cardEvent(glide, leaves: true, zoom: 1.5, at: 100.1)
        XCTAssertTrue(event.contains("\"type\":\"card\",\"from\":52,\"to\":8,\"since\":"), event)
        XCTAssertTrue(event.contains("\"leaves\":true"), event)
        let since = try XCTUnwrap(event.firstMatch(of: /"since":(\d+)/).flatMap { Double($0.1) })
        XCTAssertEqual(since / 1000, Date.now.timeIntervalSince1970 - 0.1, accuracy: 1)
        XCTAssertTrue(ShellScript.cardEvent(nil, leaves: false, zoom: 1, at: 100).contains("\"from\":null"))
    }
}

// The card takes the rail's room while there is none, and gives it back: the window's part and the page's, both ways.
@MainActor
final class WindowCardGlideTests: XCTestCase {
    private var harness: WindowHarness!
    private var others: [WindowHarness] = []

    override func tearDown() async throws {
        for other in others { await other.tearDown(keepingDefaults: true) }
        others = []
        await harness?.tearDown()
        harness = nil
    }

    private static let signIn = FakeConsole.html(title: "Sign in", console: false)
    private static let console = FakeConsole.html(title: "Northwind", rail: true)
    private let whole = Card.inset
    private var beside: CGFloat { ChromeLayout.make(zoom: 1, titlebar: harness.titlebar.height).rail }

    @discardableResult
    private func start(signedIn: Bool = false) -> InstancePage {
        harness = WindowHarness()
        harness.html = { _ in signedIn ? Self.console : Self.signIn }
        let page = harness.show(0, until: signedIn ? .console : .publicPage)
        harness.evaluate("window.moved = 0; new MutationObserver(() => window.moved++).observe(document.documentElement, { attributes: true, attributeFilter: ['data-shell-moving'] })")
        return page
    }

    // As the console does it, in the page that is open.
    private func turn(signedIn: Bool) {
        harness.evaluate("document.body.innerHTML = new DOMParser().parseFromString(\(ShellScript.literal(signedIn ? Self.console : Self.signIn)), 'text/html').body.innerHTML; 1")
    }

    // A thousand times as long, with the timer that ends a movement whose clock stands still.
    private func slow() {
        harness.evaluate("""
        if (!window.slowed) {
          window.slowed = true;
          const animate = Element.prototype.animate, wait = window.setTimeout.bind(window);
          Element.prototype.animate = function (frames, times) { return animate.call(this, frames, { ...times, duration: times.duration * 1000 }); };
          window.setTimeout = (run, time) => wait(run, time > 300 ? time * 1000 : time);
        }
        1
        """)
    }

    private func waitForThePagesMovement() {
        harness.settle { harness.string("(document.querySelector('[data-shell-way] i')?.nextElementSibling?.firstChild.getAnimations()[0]?.playState) || ''") == "running" }
    }

    // To a part of the way, after the moment in which everything stands still.
    private func go(to part: Double) {
        harness.evaluate("for (const move of document.getAnimations()) { move.pause(); move.currentTime = \((CardGlide.lead + CardGlide.duration * part) * 1_000_000); if (\(part) === 1) move.finish(); }")
    }

    private var drawnEdge: Double { Double(harness.string("String(document.querySelector('[data-shell-way] > div:not([data-shell-gone]) > i')?.getBoundingClientRect().left)")) ?? .nan }
    private func opacity(_ selector: String) -> Double { Double(harness.string("getComputedStyle(document.querySelector('\(selector)')).opacity")) ?? .nan }
    private func left(_ selector: String) -> Double { Double(harness.string("String(document.querySelector('\(selector)').getBoundingClientRect().left)")) ?? .nan }

    private var address: NSView { harness.window.contentView!.firstDescendant { $0 is AddressLabel }! }

    private func assertAtRest(_ what: String, moves: Int? = nil, file: StaticString = #filePath, line: UInt = #line) {
        harness.rest()
        XCTAssertEqual(harness.string("[document.querySelectorAll('[data-shell-way], [data-shell-gone]').length, document.documentElement.hasAttribute('data-shell-moving'), document.getAnimations().length].join()"), "0,false,0", what, file: file, line: line)
        if let moves { XCTAssertEqual(harness.string("String(window.moved)"), "\(2 * moves)", what, file: file, line: line) }
    }

    // On a busy Mac a page may show before it has said that it is a sign-in. The card then turns round before it has left.
    private func assertStandsStill(_ what: String, file: StaticString = #filePath, line: UInt = #line) {
        XCTAssertEqual(harness.controller.glide?.from, harness.controller.glide?.to, what, file: file, line: line)
    }

    func testSigningInAndOutMoveTheCardOnceEachWay() throws {
        let page = start(), controller = harness.controller, first = controller.glide
        assertStandsStill("nothing moves when the window first shows")
        XCTAssertEqual(left("body"), whole)
        let buttons = [#selector(MainWindowController.toggleSidebar(_:)), #selector(WKWebView.goBack(_:))].map { harness.fromTop(harness.titlebarButton($0)).minX }
        let middle = harness.fromTop(address).midX

        turn(signedIn: true)
        harness.settle { controller.glide != first }
        let there = try XCTUnwrap(controller.glide)
        XCTAssertEqual([there.from, there.to], [whole, beside])
        XCTAssertEqual(page.mode, .console)
        assertAtRest("signed in", moves: 1)
        XCTAssertEqual(controller.glide, there, "one movement")
        // Core Animation reports the end about when the clock does, sometimes after it.
        harness.settle { address.isHidden }
        XCTAssertTrue(address.isHidden, "the name has faded out and is gone")
        XCTAssertEqual(left("[data-sidebar-panel]"), beside)

        turn(signedIn: false)
        harness.settle { controller.glide != there }
        let back = try XCTUnwrap(controller.glide)
        XCTAssertEqual([back.from, back.to], [beside, whole])
        XCTAssertFalse(address.isHidden)
        assertAtRest("signed out", moves: 2)
        XCTAssertEqual(controller.glide, back)
        XCTAssertEqual(left("body"), whole)
        XCTAssertEqual(harness.fromTop(address).midX, middle)
        XCTAssertEqual([#selector(MainWindowController.toggleSidebar(_:)), #selector(WKWebView.goBack(_:))].map { harness.fromTop(harness.titlebarButton($0)).minX }, buttons)
    }

    func testOnTheWayThePageStandsLaidOutForItsEndWhileTheEdgeTheRailAndTheWordsMove() {
        start()
        slow()
        turn(signedIn: true)
        waitForThePagesMovement()
        let panel = "[data-sidebar-panel]", rail = ".sidebar-motion [data-sidebar-rail]", way = Double(beside - whole)
        let width = harness.string("String(document.querySelector('[data-sidebar-follows]').offsetWidth)")
        go(to: 0)
        XCTAssertEqual(drawnEdge, whole, accuracy: 0.1)
        XCTAssertEqual(left(panel), whole, accuracy: 0.1)
        XCTAssertEqual(left(rail), -way, accuracy: 0.1, "the rail comes from the edge")
        XCTAssertEqual(opacity(rail), 0, accuracy: 0.01)
        go(to: 0.25)
        XCTAssertEqual(drawnEdge, whole + way * 0.7791, accuracy: 0.2)
        XCTAssertEqual(left(panel), drawnEdge, accuracy: 0.1)
        XCTAssertEqual(left(rail), drawnEdge - Double(beside), accuracy: 0.1)
        XCTAssertEqual(opacity(rail), 0.7791, accuracy: 0.01)
        XCTAssertEqual(opacity("[data-shell-gone=words] > main"), 0, accuracy: 0.01)
        go(to: 1)
        assertAtRest("signed in")
        XCTAssertEqual(harness.string("String(document.querySelector('[data-sidebar-follows]').offsetWidth)"), width, "laid out once")
        XCTAssertEqual(left(panel), beside)

        slow()
        turn(signedIn: false)
        waitForThePagesMovement()
        go(to: 0)
        XCTAssertEqual(drawnEdge, beside, accuracy: 0.1)
        XCTAssertEqual(left("main"), whole + way / 2, accuracy: 0.1, "the words are in the card's middle all the way")
        go(to: 0.25)
        XCTAssertEqual(drawnEdge, beside - way * 0.7791, accuracy: 0.2)
        XCTAssertEqual(left("[data-shell-gone=rail] > *"), drawnEdge - Double(beside), accuracy: 0.1, "the rail leaves with the edge")
        XCTAssertEqual(opacity("[data-shell-gone=rail] > *"), 1 - 0.7791, accuracy: 0.01)
        go(to: 1)
        assertAtRest("signed out")
        XCTAssertEqual(left("main"), whole)
    }

    func testThePageTurnsRoundFromWhereItIs() {
        start()
        slow()
        turn(signedIn: true)
        waitForThePagesMovement()
        go(to: 0.1)
        let edge = drawnEdge
        XCTAssertEqual(edge, whole + (beside - whole) * 0.2698, accuracy: 0.2)
        turn(signedIn: false)
        XCTAssertEqual(drawnEdge, edge, accuracy: 0.5)
        waitForThePagesMovement()
        go(to: 0)
        XCTAssertEqual(drawnEdge, edge, accuracy: 0.5)
        go(to: 1)
        assertAtRest("turned round")
        XCTAssertEqual(left("body"), whole)
    }

    func testSwitchingBetweenASignedInAndASignedOutInstanceTurnsRoundOnTheWay() throws {
        harness = WindowHarness()
        harness.html = { $0.name == "Northwind" ? Self.console : Self.signIn }
        let controller = harness.controller, ids = harness.store.instances.map(\.id)
        let console = harness.show(0), signIn = harness.show(1, until: .publicPage)
        controller.show(ids[0])
        let there = try XCTUnwrap(controller.glide)
        XCTAssertEqual([there.from, there.to], [whole, beside])
        XCTAssertNotNil(address.layer?.animation(forKey: "card.position.x"), "the name goes with the card")
        XCTAssertNotNil(address.layer?.animation(forKey: "card.opacity"), "and fades")
        harness.settle { CACurrentMediaTime() > there.announced + CardGlide.lead + 0.02 }
        controller.show(ids[1])
        let back = try XCTUnwrap(controller.glide)
        XCTAssertEqual(back.from, there.edge(at: back.announced), accuracy: 0.01)
        XCTAssertGreaterThan(back.from, whole)
        XCTAssertEqual(back.to, whole)
        assertAtRest("back at the sign-in")
        harness.settle { console.superview == nil && signIn.alphaValue == 1 }
        XCTAssertNil(console.superview)
        XCTAssertEqual(signIn.alphaValue, 1)
        XCTAssertEqual(left("body"), whole)

        // The page that left with the movement stands in its place when it comes back.
        controller.show(ids[0])
        assertAtRest("in the console")
        harness.settle { signIn.superview == nil && console.alphaValue == 1 }
        XCTAssertEqual(console.alphaValue, 1)
        XCTAssertEqual(left("[data-sidebar-panel]"), beside)

        // Turned round once more, the name still fades out: the end of the movement before doesn't take it away.
        controller.show(ids[1])
        let away = try XCTUnwrap(controller.glide)
        harness.settle { CACurrentMediaTime() > away.announced + CardGlide.lead + 0.02 }
        controller.show(ids[0])
        let home = try XCTUnwrap(controller.glide)
        XCTAssertNotEqual(home, away)
        harness.settle { CACurrentMediaTime() > home.announced + CardGlide.lead + 0.02 }
        let gone = address.isHidden
        XCTAssertFalse(gone && !home.isOver(at: CACurrentMediaTime() + 0.05), "gone on the way")
        harness.settle { address.isHidden }
        XCTAssertTrue(address.isHidden)
    }

    func testWithReduceMotionTheCardIsThereAtOnce() {
        start()
        let controller = harness.controller
        harness.reducesMotion = true
        for signedIn in [true, false] {
            turn(signedIn: signedIn)
            harness.settle { controller.currentPage?.mode == (signedIn ? .console : .publicPage) }
            XCTAssertNil(controller.glide)
            XCTAssertNil(address.layer?.animation(forKey: "card.position.x"))
            assertAtRest("signed \(signedIn ? "in" : "out")", moves: 0)
            XCTAssertEqual(left(signedIn ? "[data-sidebar-panel]" : "body"), signedIn ? beside : whole)
        }
        harness.html = { _ in Self.console }
        harness.show(1)
        XCTAssertNil(controller.glide, "a page made meanwhile")
        XCTAssertNil(address.layer?.animation(forKey: "card.position.x"))
        harness.show(0, until: .publicPage)
        XCTAssertNil(controller.glide)

        harness.reducesMotion = false
        harness.evaluate("window.moved = 0")
        turn(signedIn: true)
        harness.settle { controller.glide != nil }
        XCTAssertEqual(controller.glide?.to, beside, "switched off, the next one moves again")
        assertAtRest("in motion again", moves: 1)
    }

    func testAZoomAndFullScreenMoveNothing() {
        for signedIn in [false, true] {
            let page = start(signedIn: signedIn), controller = harness.controller, window = harness.window
            others.append(harness)
            let selector = signedIn ? "[data-sidebar-panel]" : "body"
            controller.zoomIn(nil)
            harness.settle { page.webView.pageZoom > 1 && !controller.placementQueued }
            assertStandsStill("zoomed")
            assertAtRest("zoomed", moves: 0)
            XCTAssertEqual(left(selector) * page.webView.pageZoom, signedIn ? ChromeLayout.make(zoom: page.webView.pageZoom, titlebar: harness.titlebar.height).rail : whole, accuracy: 0.1)
            controller.windowWillEnterFullScreen(Notification(name: NSWindow.willEnterFullScreenNotification, object: window))
            controller.windowDidEnterFullScreen(Notification(name: NSWindow.didEnterFullScreenNotification, object: window))
            controller.windowWillExitFullScreen(Notification(name: NSWindow.willExitFullScreenNotification, object: window))
            controller.windowDidExitFullScreen(Notification(name: NSWindow.didExitFullScreenNotification, object: window))
            harness.settle { !controller.placementQueued }
            assertStandsStill("after full screen")
            assertAtRest("after full screen", moves: 0)
        }
        harness = nil
    }

    func testAKnownConsoleKeepsTheRailsRoomWhileItLoadsAndGivesItAwayOnceItAsksForASignIn() throws {
        start(signedIn: true)
        let suite = harness.suite
        for signedIn in [true, false] {
            others.append(harness)
            harness = WindowHarness(suite: suite)
            harness.html = { _ in signedIn ? Self.console : Self.signIn }
            harness.show(0, until: signedIn ? .console : .publicPage)
            guard !signedIn else {
                XCTAssertNil(harness.controller.glide, "nothing moves at a start like the last one")
                continue
            }
            let glide = try XCTUnwrap(harness.controller.glide)
            XCTAssertEqual([glide.from, glide.to], [beside, whole])
        }
        assertAtRest("signed out")
        XCTAssertEqual(left("body"), whole)
    }

    // The console opens under its own address with a spinner before it knows whether somebody is signed in.
    func testTheConsolesSpinnerKeepsThePlaceTheAppKnows() {
        let spinner = "<!doctype html><title>Kaeso</title><body style=\"margin: 0\"><div id=\"root\"><main><h1>Opening</h1><span role=\"status\"></span></main></div>"
        start(signedIn: true)
        let suite = harness.suite
        others.append(harness)
        harness = WindowHarness(suite: suite)
        harness.html = { _ in spinner }
        XCTAssertFalse(harness.show(0, until: .publicPage).shellFrame.bare)
        XCTAssertEqual(left("body"), beside)
        XCTAssertNil(harness.controller.glide)
        harness.evaluate("document.querySelector('[role=status]').remove()")
        harness.settle { harness.controller.glide != nil }
        XCTAssertEqual(harness.controller.glide?.to, whole, "a page with something to do there has the rail's room")
        assertAtRest("no spinner")
        XCTAssertTrue(harness.show(1, until: .publicPage).shellFrame.bare, "nobody has signed in there yet")
        XCTAssertEqual(left("body"), whole)
    }

    func testAProblemTakesTheRailsRoomAndTheConsoleGetsItBack() throws {
        let page = start(signedIn: true), controller = harness.controller
        harness.settle { !NetworkMonitor.shared.state.interfaces.isEmpty }
        page.recordFailure(URLError(.cannotFindHost), provisional: true)
        let away = try XCTUnwrap(controller.glide)
        XCTAssertEqual([away.from, away.to], [beside, whole])
        XCTAssertNotNil(page.superview?.layer?.animation(forKey: "card.bounds.size.width"), "the page is cut where the card is")
        harness.settle { away.isOver(at: CACurrentMediaTime()) }
        XCTAssertEqual(harness.fromTop(page).minX, whole)
        page.webView.loadHTMLString(Self.console, baseURL: page.instance.url)
        harness.settle { page.problem == nil && page.mode == .console && !page.webView.isLoading }
        harness.settle { controller.glide != away }
        XCTAssertEqual(controller.glide?.to, beside)
        assertAtRest("the console again")
        XCTAssertEqual(left("[data-sidebar-panel]"), beside)
    }

    // WebKit stops the frames and the clock of a page nobody sees; its card and what the app knows of it must not wait for them.
    func testAPageWithoutFramesOrOutOfSightArrivesToo() {
        let page = start()
        harness.evaluate("window.requestAnimationFrame = () => 0")
        turn(signedIn: true)
        harness.settle { page.mode == .console }
        XCTAssertEqual(page.mode, .console)
        assertAtRest("without frames", moves: 1)

        slow()
        turn(signedIn: false)
        XCTAssertEqual(harness.string("String(document.documentElement.hasAttribute('data-shell-moving'))"), "true")
        harness.evaluate("Object.defineProperty(document, 'hidden', { configurable: true, get: () => true }); document.dispatchEvent(new Event('visibilitychange'))")
        harness.settle { page.mode == .publicPage }
        assertAtRest("hidden on the way", moves: 2)
        XCTAssertEqual(left("body"), whole)
        turn(signedIn: true)
        harness.settle { page.mode == .console }
        assertAtRest("hidden all the while", moves: 2)
        XCTAssertEqual(left("[data-sidebar-panel]"), beside)
    }

    func testAnEarlierConsoleWithoutARailMovesNothing() {
        harness = WindowHarness(size: NSSize(width: 900, height: 700))
        harness.html = { _ in Self.signIn }
        let page = harness.show(0, until: .publicPage)
        harness.evaluate("document.body.innerHTML = new DOMParser().parseFromString(\(ShellScript.literal(FakeConsole.html(title: "Northwind"))), 'text/html').body.innerHTML; 1")
        harness.settle { page.mode == .console }
        XCTAssertNil(harness.controller.glide)
        XCTAssertEqual(harness.string("String(document.documentElement.hasAttribute('data-shell-moving'))"), "false")
    }
}

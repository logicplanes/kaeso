import AppKit
import WebKit
import XCTest
@testable import Kaeso

@MainActor
final class RelaunchTests: XCTestCase {
    private var harnesses: [WindowHarness] = []
    private let suite = DefaultsSuite()

    override func tearDown() async throws {
        for harness in harnesses { await harness.tearDown(keepingDefaults: true) }
        harnesses = []
        suite.remove()
    }

    // The app before an update quits: its window closes, and the next launch reads what it saved.
    private func launch() -> WindowHarness {
        harnesses.last?.window.orderOut(nil)
        let harness = WindowHarness(style: .solid, suite: suite)
        harnesses.append(harness)
        return harness
    }

    // The test runs on the main run loop, which WebKit answers on, so the check is awaited by turning it.
    private func isBusy(_ harness: WindowHarness) -> Bool {
        var busy: Bool?
        Task { busy = await harness.controller.isBusy() }
        harness.settle { busy != nil }
        return busy ?? false
    }

    func testAnUpdateRelaunchOpensTheSameInstanceAtTheSamePageInTheSameFrame() throws {
        let before = launch()
        before.show(1)
        before.evaluate("history.pushState({}, '', '/settings/instance/updates?tab=history')")
        let screen = try XCTUnwrap(NSScreen.main).visibleFrame
        let frame = NSRect(x: screen.minX + 70, y: screen.minY + 40, width: min(1100, screen.width - 140), height: min(700, screen.height - 80))
        before.window.setFrame(frame, display: false)
        XCTAssertEqual(before.window.frame, frame)
        before.controller.prepareForRelaunch()
        let contoso = before.store.instances[1]
        let saved = suite.defaults.string(forKey: WindowFrameKeeper.key(before.controller.frameKeeper.name))
        XCTAssertEqual(saved, before.window.frameDescriptor)
        XCTAssertTrue(saved?.hasPrefix("\(Int(frame.minX)) \(Int(frame.minY)) \(Int(frame.width)) \(Int(frame.height))") ?? false, saved ?? "")

        let after = launch()
        XCTAssertEqual(after.store.location, .instance(contoso.id))
        after.show(1)
        XCTAssertEqual(after.controller.currentPage?.webView.url?.absoluteString, "https://contoso.example.com/settings/instance/updates?tab=history")
        XCTAssertEqual(after.string("location.pathname + location.search"), "/settings/instance/updates?tab=history")

        let later = launch()
        later.show(1)
        XCTAssertEqual(later.string("location.pathname"), "/", "the page comes back once, after the update, not at every launch")
    }

    func testOnlyThePageInFrontComesBack() {
        let before = launch()
        before.show(0)
        before.evaluate("history.pushState({}, '', '/requests')")
        before.show(2)
        before.controller.prepareForRelaunch()

        let after = launch()
        after.show(0)
        XCTAssertEqual(after.string("location.pathname"), "/")
        after.show(2)
        XCTAssertEqual(after.string("location.pathname"), "/")
    }

    func testAPageWithAnOpenDialogOrTypedTextKeepsTheUpdateWaiting() {
        let harness = launch()
        harness.show(0)
        XCTAssertFalse(isBusy(harness))

        harness.evaluate("(() => { const d = document.createElement('div'); d.id = 'confirm'; d.setAttribute('role', 'alertdialog'); document.body.append(d); })()")
        XCTAssertTrue(isBusy(harness), "an open dialog")

        harness.evaluate("(() => { document.getElementById('confirm').remove(); const t = document.createElement('textarea'); document.body.append(t); t.focus(); })()")
        XCTAssertFalse(isBusy(harness), "an empty field holds nothing to lose")

        harness.evaluate("document.activeElement.value = 'Summarize yesterday’s failed requests'")
        XCTAssertTrue(isBusy(harness), "text someone typed")

        harness.evaluate("(() => { const box = document.createElement('input'); box.type = 'checkbox'; document.body.append(box); box.focus(); })()")
        XCTAssertFalse(isBusy(harness), "a checkbox holds no text")

        harness.show(1)
        harness.evaluate("(() => { const i = document.createElement('input'); i.type = 'search'; i.value = 'gpt'; document.body.append(i); i.focus(); })()")
        harness.show(0)
        XCTAssertTrue(isBusy(harness), "every page the app keeps counts, not only the one in front")
    }

    func testAnotherSitesPageIsNeverWhereAnInstanceOpens() async {
        let instance = Instance.example("Northwind", url: "https://northwind.example.com")
        WindowHarness.refuseNetwork(WKWebsiteDataStore(forIdentifier: instance.id))
        let page = InstancePage(
            instance: instance,
            geometry: ShellGeometry(titlebar: 52, leading: 92),
            appearance: ShellAppearance(sidebar: "solid", transparency: 0, styles: ["solid"]),
            methods: AuthMethodsReader { _ in throw URLError(.cannotFindHost) },
            defaults: suite.defaults,
            start: URL(string: "https://idp.example.com/authorize")
        )
        XCTAssertEqual(page.webView.url?.host(), "northwind.example.com")
        page.webView.stopLoading()
        try? await WKWebsiteDataStore.remove(forIdentifier: instance.id)
    }

    func testARemovedInstanceForgetsItsPageToo() {
        let memory = PageMemory(defaults: suite.defaults)
        let id = UUID()
        memory.rememberRelaunch(at: URL(string: "https://northwind.example.com/requests")!, for: id)
        memory.forget(UUID())
        memory.forget(id)
        XCTAssertNil(memory.takeRelaunch(for: id))

        memory.rememberRelaunch(at: URL(string: "https://northwind.example.com/requests")!, for: id)
        memory.forget(UUID())
        XCTAssertEqual(memory.takeRelaunch(for: id)?.path(), "/requests", "removing another instance keeps it")
    }

    func testAPageSavedForARelaunchThatDidntComeNeverOpensLater() {
        let memory = PageMemory(defaults: suite.defaults)
        let northwind = UUID()
        let contoso = UUID()
        memory.rememberRelaunch(at: URL(string: "https://northwind.example.com/requests")!, for: northwind)
        memory.rememberRelaunch(at: URL(string: "https://contoso.example.com/keys")!, for: contoso)
        XCTAssertNil(memory.takeRelaunch(for: northwind), "only the page in front at the last try comes back")
        memory.forgetRelaunch()
        XCTAssertNil(memory.takeRelaunch(for: contoso))
    }

    func testTheAppComesBackShownInTheDockClosedOrHidden() {
        let window = NSWindow(contentRect: NSRect(x: 0, y: 0, width: 400, height: 300), styleMask: [.titled, .miniaturizable], backing: .buffered, defer: true)
        XCTAssertEqual(RelaunchLook.of(appHidden: false, window: window), .closed)
        XCTAssertEqual(RelaunchLook.of(appHidden: false, window: nil), .closed)
        XCTAssertEqual(RelaunchLook.of(appHidden: true, window: window), .hidden)
        window.alphaValue = 0
        window.ignoresMouseEvents = true
        window.orderFront(nil)
        defer { window.orderOut(nil) }
        XCTAssertEqual(RelaunchLook.of(appHidden: false, window: window), .shown)
    }

    func testThePageComesBackOnAnyLaunchSoonAfterTheUpdateAndTheLookOnlyWithNobodyAtTheMac() {
        let clock = SteppingClock()
        func remember(_ look: RelaunchLook) -> Relaunch {
            let note = Relaunch(look: look, at: clock.now, front: "com.example.editor")
            Relaunch.remember(note, in: suite.defaults)
            return note
        }
        let closed = remember(.closed)
        clock.advance(by: 30)
        XCTAssertEqual(Relaunch.take(at: clock.now, from: suite.defaults), closed)
        XCTAssertNil(Relaunch.take(at: clock.now, from: suite.defaults), "once")
        XCTAssertTrue(Relaunch.isUntouched(since: closed.at, at: clock.now, idle: 45))

        let hidden = remember(.hidden)
        clock.advance(by: 30)
        XCTAssertEqual(Relaunch.take(at: clock.now, from: suite.defaults), hidden, "the page someone was on comes back however the app opened")
        XCTAssertFalse(Relaunch.isUntouched(since: hidden.at, at: clock.now, idle: 5), "someone at the Mac since may have opened the app, and wants to see it")

        _ = remember(.hidden)
        clock.advance(by: Relaunch.lasts + 1)
        XCTAssertNil(Relaunch.take(at: clock.now, from: suite.defaults), "an update that never relaunched the app leaves nothing for a later launch")

        _ = remember(.hidden)
        XCTAssertNil(Relaunch.take(at: clock.now - 60, from: suite.defaults), "a clock set back doesn't count")
        suite.defaults.set(Data("not json".utf8), forKey: "relaunch")
        XCTAssertNil(Relaunch.take(at: clock.now, from: suite.defaults))

        _ = remember(.minimized)
        Relaunch.forget(in: suite.defaults)
        XCTAssertNil(Relaunch.take(at: clock.now, from: suite.defaults), "coming back to the app forgets it")
    }

    func testTheKeyboardGoesBackOnlyWhileNobodyHasTouchedTheMacSinceTheLaunch() {
        let launch = Date(timeIntervalSinceReferenceDate: 800_000_000)
        XCTAssertTrue(Relaunch.isUntouched(since: launch, at: launch + 2, idle: 200), "Sparkle put the app in front")
        XCTAssertFalse(Relaunch.isUntouched(since: launch, at: launch + 20, idle: 3), "someone clicked the app and chose it")
        XCTAssertFalse(Relaunch.isUntouched(since: launch, at: launch + Relaunch.lasts + 1, idle: .infinity))
        XCTAssertFalse(Relaunch.isUntouched(since: launch, at: launch - 1, idle: .infinity))
    }

    func testTheKeyboardGoesBackToTheAppUsedLastNotTheScreenSaverOrTheLoginWindow() {
        var last = Relaunch.lastUsed(after: nil, activated: "com.example.editor", regular: true, isSelf: false)
        XCTAssertEqual(last, "com.example.editor")
        last = Relaunch.lastUsed(after: last, activated: "com.apple.ScreenSaver.Engine", regular: false, isSelf: false)
        last = Relaunch.lastUsed(after: last, activated: "com.apple.loginwindow", regular: false, isSelf: false)
        XCTAssertEqual(last, "com.example.editor")
        last = Relaunch.lastUsed(after: last, activated: "app.kaeso.desktop", regular: true, isSelf: true)
        XCTAssertNil(last, "someone who used the app last keeps it")
        last = Relaunch.lastUsed(after: last, activated: "com.apple.ScreenSaver.Engine", regular: false, isSelf: false)
        XCTAssertNil(last)
        last = Relaunch.lastUsed(after: "com.example.editor", activated: nil, regular: true, isSelf: false)
        XCTAssertEqual(last, "com.example.editor", "an app without a bundle identifier can't be found again")
    }
}

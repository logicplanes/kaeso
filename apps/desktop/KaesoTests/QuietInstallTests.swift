import AppKit
import XCTest
@testable import Kaeso

@MainActor
final class QuietInstallTests: XCTestCase {
    private let clock = SteppingClock()
    private let center = NotificationCenter()
    private var moment = QuietInstaller.Moment(active: true, idle: 0, onScreen: true)
    private var launching: QuietInstaller.Moment?
    private var busy = false
    private var events: [String] = []
    private var unanswered: [CheckedContinuation<Bool, Never>] = []

    private func installer() -> QuietInstaller {
        let installer = QuietInstaller(now: clock.reading, moment: { [unowned self] in moment }, center: center, every: nil)
        installer.isBusy = { [unowned self] in busy }
        installer.prepare = { [unowned self] in events.append("prepare") }
        return installer
    }

    private func leaveTheApp() {
        moment.active = false
        center.post(name: NSApplication.didResignActiveNotification, object: nil)
    }

    private func comeBack() {
        moment.active = true
        moment.idle = 0
        center.post(name: NSApplication.didBecomeActiveNotification, object: nil)
    }

    private func wait(minutes: Double, touched: Bool = false) {
        clock.advance(by: minutes * 60)
        moment.idle = touched ? 0 : moment.idle + minutes * 60
    }

    func testNothingInstallsBeforeAnUpdateIsReady() async {
        let installer = installer()
        leaveTheApp()
        wait(minutes: 60)
        await installer.tick()
        XCTAssertEqual(events, [])
        XCTAssertFalse(installer.isWaiting)
    }

    func testAnUpdateWaitsAsLongAsTheAppIsInFront() async {
        let installer = installer()
        installer.ready { self.events.append("install") }
        XCTAssertTrue(installer.isWaiting)
        for _ in 0..<24 {
            wait(minutes: 60)
            await installer.tick()
        }
        XCTAssertEqual(events, [], "someone looking at the app is never interrupted, however long they don't touch it")
    }

    func testAnUpdateInstallsOnceTheAppHasBeenInTheBackgroundAndNobodyIsAtTheMac() async {
        let installer = installer()
        installer.ready { self.events.append("install") }
        leaveTheApp()
        moment.onScreen = false
        wait(minutes: 9, touched: true)
        await installer.tick()
        XCTAssertEqual(events, [], "the app has been in the background for only 9 minutes")
        wait(minutes: 2)
        await installer.tick()
        XCTAssertEqual(events, [], "someone typed in another app 2 minutes ago")
        wait(minutes: 1)
        await installer.tick()
        XCTAssertEqual(events, ["prepare", "install"])
    }

    func testAWindowOnScreenWaitsLongerForNobodyToBeAtTheMac() async {
        let installer = installer()
        installer.ready { self.events.append("install") }
        leaveTheApp()
        moment.onScreen = true
        wait(minutes: 14)
        await installer.tick()
        XCTAssertEqual(events, [], "someone may still be reading the page beside another app")
        wait(minutes: 1)
        await installer.tick()
        XCTAssertEqual(events, ["prepare", "install"])
    }

    func testComingBackToTheAppStartsTheWaitAgain() async {
        let installer = installer()
        installer.ready { self.events.append("install") }
        leaveTheApp()
        moment.onScreen = false
        wait(minutes: 8)
        comeBack()
        leaveTheApp()
        wait(minutes: 8)
        await installer.tick()
        XCTAssertEqual(events, [])
        wait(minutes: 2)
        await installer.tick()
        XCTAssertEqual(events, ["prepare", "install"])
    }

    func testAnAppThatStartedInTheBackgroundCountsFromItsStart() async {
        moment = QuietInstaller.Moment(active: false, idle: 0, onScreen: false)
        let installer = installer()
        installer.ready { self.events.append("install") }
        wait(minutes: 10)
        await installer.tick()
        XCTAssertEqual(events, ["prepare", "install"])
    }

    func testTextInAPageOrAnOpenDialogKeepsTheUpdateWaiting() async {
        let installer = installer()
        installer.ready { self.events.append("install") }
        leaveTheApp()
        moment.onScreen = false
        busy = true
        wait(minutes: 120)
        await installer.tick()
        XCTAssertEqual(events, [], "a relaunch would lose what someone typed")
        busy = false
        wait(minutes: 1)
        await installer.tick()
        XCTAssertEqual(events, ["prepare", "install"])
    }

    func testSomeoneWhoComesBackWhileThePageIsAskedKeepsTheApp() async {
        let installer = installer()
        installer.ready { self.events.append("install") }
        leaveTheApp()
        moment.onScreen = false
        wait(minutes: 30)
        installer.isBusy = { [unowned self] in
            comeBack()
            return false
        }
        await installer.tick()
        XCTAssertEqual(events, [])
    }

    func testAPageStuckInAScriptHoldsTheUpdateUntilItAnswersAndThenInstallsItOnce() async {
        let installer = installer()
        installer.ready { self.events.append("install") }
        leaveTheApp()
        moment.onScreen = false
        wait(minutes: 10)
        installer.isBusy = { [unowned self] in await withCheckedContinuation { unanswered.append($0) } }
        let first = Task { await installer.tick() }
        while unanswered.count < 1 { await Task.yield() }
        wait(minutes: 1)
        let second = Task { await installer.tick() }
        while unanswered.count < 2 { await Task.yield() }
        XCTAssertEqual(events, [], "a page that doesn't answer may hold text someone typed")

        for question in unanswered { question.resume(returning: false) }
        await first.value
        await second.value
        XCTAssertEqual(events, ["prepare", "install"], "the answers a stuck page gives at once install once")
    }

    func testAnAppThatDidntQuitTriesAgainAtTheNextQuietMoment() async {
        let installer = installer()
        installer.ready { self.events.append("install") }
        leaveTheApp()
        moment.onScreen = false
        wait(minutes: 10)
        await installer.tick()
        wait(minutes: 1)
        await installer.tick()
        XCTAssertEqual(events, ["prepare", "install", "prepare", "install"])
    }

    func testAnUpdateWaitsWhileThePersonWantsToBeAskedFirst() async {
        let installer = installer()
        installer.ready { self.events.append("install") }
        installer.paused = true
        leaveTheApp()
        moment.onScreen = false
        wait(minutes: 60)
        await installer.tick()
        XCTAssertEqual(events, [], "only quitting the app or Check for Updates… installs it")
        XCTAssertTrue(installer.isWaiting)
        installer.paused = false
        await installer.tick()
        XCTAssertEqual(events, ["prepare", "install"])
    }

    func testChoosingToBeAskedWhileThePageIsAskedKeepsTheApp() async {
        let installer = installer()
        installer.ready { self.events.append("install") }
        leaveTheApp()
        moment.onScreen = false
        wait(minutes: 60)
        installer.isBusy = { [unowned installer] in
            installer.paused = true
            return false
        }
        await installer.tick()
        XCTAssertEqual(events, [])
    }

    func testTheRuleItself() {
        let time = QuietTime()
        XCTAssertEqual(time, QuietTime(away: 600, idle: 180, idleOnScreen: 900))
        let away = QuietInstaller.Moment(active: false, idle: 180, onScreen: false)
        XCTAssertTrue(time.allows(away, inBackgroundFor: 600))
        XCTAssertFalse(time.allows(away, inBackgroundFor: nil))
        XCTAssertFalse(time.allows(away, inBackgroundFor: 599))
        XCTAssertFalse(time.allows(QuietInstaller.Moment(active: true, idle: 9_999, onScreen: false), inBackgroundFor: 9_999))
        XCTAssertFalse(time.allows(QuietInstaller.Moment(active: false, idle: 899, onScreen: true), inBackgroundFor: 9_999))
    }

    func testAnInstallerBuiltBeforeTheAppExistsCountsTheBackgroundFromItsStart() async {
        let installer = QuietInstaller(now: clock.reading, moment: { [unowned self] in launching }, center: center, every: nil)
        installer.prepare = { [unowned self] in events.append("prepare") }
        installer.ready { self.events.append("install") }
        wait(minutes: 20)
        await installer.tick()
        XCTAssertEqual(events, [], "with no app to ask, no moment is quiet")
        launching = QuietInstaller.Moment(active: false, idle: 180, onScreen: false)
        await installer.tick()
        XCTAssertEqual(events, ["prepare", "install"], "an app that hasn't started is in nobody's way")
    }

    func testTheMacsOwnReadingsAreSane() {
        XCTAssertGreaterThanOrEqual(QuietInstaller.secondsSinceInput(), 0)
        XCTAssertEqual(QuietInstaller.current()?.active, NSApp.isActive)
        XCTAssertEqual(QuietInstaller.moment(of: NSApp)?.active, NSApp.isActive)
        XCTAssertNil(QuietInstaller.moment(of: nil))
    }
}

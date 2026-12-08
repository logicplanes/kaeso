import AppKit
import Combine
import Sparkle
import XCTest
@testable import Kaeso

@MainActor
final class UpdatesTests: XCTestCase {
    private let feed = "https://github.com/logicplanes/kaeso/releases/latest/download/appcast.xml"
    private let key = Data(repeating: 7, count: 32).base64EncodedString()
    private let app = Bundle(for: AppDelegate.self)

    nonisolated private let suite = DefaultsSuite()

    nonisolated override func tearDown() {
        suite.remove()
        super.tearDown()
    }

    private func appMenu(updater: AnyObject? = nil) throws -> NSMenu {
        let bar = MainMenu.build(app: NSObject(), window: NSObject(), instances: NSMenu(title: "Instance"), updater: updater)
        return try XCTUnwrap(bar.items.first?.submenu)
    }

    private final class SparkleSettings: AutomaticUpdates {
        var automaticallyChecksForUpdates: Bool
        var automaticallyDownloadsUpdates: Bool

        init(checks: Bool = false, downloads: Bool = false) {
            automaticallyChecksForUpdates = checks
            automaticallyDownloadsUpdates = downloads
        }
    }

    func testABuildWithoutTheKeyNeverStartsTheUpdater() {
        XCTAssertEqual(app.object(forInfoDictionaryKey: "SUPublicEDKey") as? String, "")
        XCTAssertNil(UpdateFeed(info: app.infoDictionary ?? [:]))
        XCTAssertNil(Updates().controller)
        XCTAssertNil(Updates(info: [:]).controller)
        XCTAssertNil(Updates(info: [:], defaults: suite.defaults).choice, "a build that can't update itself offers no choice")
    }

    func testTheFeedOffersOnlyTheLatestStableRelease() {
        XCTAssertEqual(app.object(forInfoDictionaryKey: "SUFeedURL") as? String, feed)
        XCTAssertEqual(app.object(forInfoDictionaryKey: "SUEnableInstallerLauncherService") as? Bool, true)
        XCTAssertNil(app.object(forInfoDictionaryKey: "SUEnableDownloaderService"), "the app may connect out, so Sparkle needs no downloader service")
    }

    func testSparkleChecksTheSignatureBeforeItOpensTheDiskImage() {
        XCTAssertEqual(app.object(forInfoDictionaryKey: "SUVerifyUpdateBeforeExtraction") as? Bool, true)
    }

    func testAReleaseBuildWithItsKeyStartsTheUpdater() throws {
        let info: [String: Any] = ["SUPublicEDKey": " \(key)\n", "SUFeedURL": feed]
        XCTAssertEqual(UpdateFeed(info: info), UpdateFeed(info: ["SUPublicEDKey": key, "SUFeedURL": feed]))
        XCTAssertEqual(UpdateFeed(info: info)?.url.absoluteString, feed)
        let updates = Updates(info: info.merging(["CFBundleShortVersionString": "1.4.2"]) { $1 }, startingUpdater: false, defaults: suite.defaults)
        XCTAssertNotNil(updates.controller)
        XCTAssertEqual(updates.choice?.automatic, true)
        XCTAssertEqual(updates.choice?.shellState, ShellUpdates(automatic: true, version: "1.4.2"), "the console shows the version that runs")
    }

    func testAKeyThatIsNoEd25519KeyOrAFeedWithoutHTTPSLeavesTheUpdaterOff() {
        for wrong in ["", "   ", "not a key", Data(count: 16).base64EncodedString(), Data(count: 64).base64EncodedString()] {
            XCTAssertNil(UpdateFeed(info: ["SUPublicEDKey": wrong, "SUFeedURL": feed]), wrong)
        }
        for wrong in ["", "http://github.com/logicplanes/kaeso/releases/latest/download/appcast.xml", "appcast.xml", "https://"] {
            XCTAssertNil(UpdateFeed(info: ["SUPublicEDKey": key, "SUFeedURL": wrong]), wrong)
        }
        XCTAssertNil(UpdateFeed(info: ["SUPublicEDKey": key]))
        XCTAssertNil(Updates(info: ["SUPublicEDKey": "", "SUFeedURL": feed], startingUpdater: false).controller)
    }

    func testOnlyAFeedOnThisMacMayUsePlainHTTP() {
        for local in ["http://127.0.0.1:8000/appcast.xml", "http://127.8.9.10/appcast.xml", "http://localhost:8000/appcast.xml", "HTTP://LOCALHOST/appcast.xml", "http://[::1]:8000/appcast.xml"] {
            XCTAssertEqual(UpdateFeed(info: ["SUPublicEDKey": key, "SUFeedURL": local])?.url.absoluteString, local)
        }
        for remote in ["http://192.168.1.20:8000/appcast.xml", "http://kaeso.example.com/appcast.xml", "http://127.0.0.1.example.com/appcast.xml", "http://localhost.example.com/appcast.xml", "http://127.1/appcast.xml", "http://127.0.0.256/appcast.xml", "http://[::ffff:127.0.0.1]/appcast.xml", "ftp://127.0.0.1/appcast.xml", "file:///tmp/appcast.xml"] {
            XCTAssertNil(UpdateFeed(info: ["SUPublicEDKey": key, "SUFeedURL": remote]), remote)
        }
    }

    func testCheckForUpdatesSitsBelowAboutAndAsksSparkle() throws {
        let updater = NSObject()
        let menu = try appMenu(updater: updater)
        XCTAssertEqual(menu.items.prefix(4).map(\.title), ["About Kaeso", "Check for Updates…", "", "Settings…"])
        XCTAssertTrue(menu.items[2].isSeparatorItem)
        let check = menu.items[1]
        XCTAssertTrue(check.target === updater)
        XCTAssertEqual(check.action, #selector(SPUStandardUpdaterController.checkForUpdates(_:)))
        XCTAssertEqual(check.keyEquivalent, "", "macOS apps give Check for Updates… no shortcut")
    }

    func testABuildThatCantUpdateItselfHasNoUpdateItem() throws {
        let menu = try appMenu()
        XCTAssertEqual(menu.items.first?.title, "About Kaeso")
        XCTAssertTrue(menu.items[1].isSeparatorItem)
        XCTAssertEqual(menu.items[2].title, "Settings…")
        XCTAssertFalse(menu.items.contains { $0.title.localizedCaseInsensitiveContains("update") }, "\(menu.items.map(\.title))")
    }

    func testTheReleaseBuildsMenuItemIsSparklesOwnCheck() throws {
        let updates = Updates(info: ["SUPublicEDKey": key, "SUFeedURL": feed], startingUpdater: false, defaults: suite.defaults)
        let controller = try XCTUnwrap(updates.controller)
        let check = try XCTUnwrap(appMenu(updater: controller).items.first { $0.action == #selector(SPUStandardUpdaterController.checkForUpdates(_:)) })
        XCTAssertTrue(check.target === controller)
        XCTAssertTrue(controller.responds(to: #selector(SPUStandardUpdaterController.checkForUpdates(_:))))
    }

    func testSparkleChecksAndInstallsByItselfUntilSomeoneChooses() {
        XCTAssertEqual(app.object(forInfoDictionaryKey: "SUEnableAutomaticChecks") as? Bool, true, "with the key, Sparkle never asks whether to check")
        XCTAssertEqual(app.object(forInfoDictionaryKey: "SUAutomaticallyUpdate") as? Bool, true)
        XCTAssertNil(app.object(forInfoDictionaryKey: "SUAllowsAutomaticUpdates"), "nothing may forbid downloading in the background")
        XCTAssertNil(app.object(forInfoDictionaryKey: "SUScheduledCheckInterval"), "Sparkle looks once a day, its default")
        XCTAssertNil(app.object(forInfoDictionaryKey: "SUShowReleaseNotes"), "the update window shows the notes when the feed has them")
    }

    func testUpdatesInstallByThemselvesUntilSomeoneChoosesAndTheChoiceIsRemembered() {
        let choice = UpdateChoice(defaults: suite.defaults)
        XCTAssertTrue(choice.automatic)
        XCTAssertEqual(choice.shellState, ShellUpdates(automatic: true))
        choice.automatic = false
        XCTAssertEqual(UpdateChoice(defaults: suite.defaults).automatic, false, "the app launched again asks first")
        XCTAssertEqual(UpdateChoice(defaults: suite.defaults).shellState, ShellUpdates(automatic: false))
        choice.automatic = true
        XCTAssertEqual(UpdateChoice(defaults: suite.defaults).automatic, true)
    }

    func testSparklesOwnSettingIsNoChoice() {
        suite.defaults.set(false, forKey: "SUAutomaticallyUpdate")
        suite.defaults.set(false, forKey: "SUEnableAutomaticChecks")
        XCTAssertTrue(UpdateChoice(defaults: suite.defaults).automatic, "an answer to Sparkle's question isn't a choice made in Kaeso")
    }

    func testAnEarlierNoToSparklesQuestionNeverTurnsChecksOff() {
        let sparkle = SparkleSettings()
        UpdateChoice(defaults: suite.defaults).apply(to: sparkle)
        XCTAssertTrue(sparkle.automaticallyChecksForUpdates)
        XCTAssertTrue(sparkle.automaticallyDownloadsUpdates)

        let asking = UpdateChoice(defaults: suite.defaults)
        asking.automatic = false
        let earlier = SparkleSettings(checks: false, downloads: true)
        asking.apply(to: earlier)
        XCTAssertTrue(earlier.automaticallyChecksForUpdates, "asking first still needs Sparkle to look for updates")
        XCTAssertFalse(earlier.automaticallyDownloadsUpdates, "Sparkle asks before it downloads")
    }

    func testChoosingInTheConsoleChangesSparkleAndTheQuietInstall() throws {
        let quiet = QuietInstaller(moment: { nil }, center: NotificationCenter(), every: nil)
        let updates = Updates(info: ["SUPublicEDKey": key, "SUFeedURL": feed], startingUpdater: false, quiet: quiet, defaults: suite.defaults)
        let choice = try XCTUnwrap(updates.choice)
        XCTAssertFalse(quiet.paused)
        let sparkle = SparkleSettings(checks: false, downloads: false)
        updates.follow(choice, in: sparkle)
        XCTAssertEqual([sparkle.automaticallyChecksForUpdates, sparkle.automaticallyDownloadsUpdates], [true, true])

        choice.automatic = false
        XCTAssertFalse(sparkle.automaticallyDownloadsUpdates, "Sparkle shows its update window instead of downloading")
        XCTAssertTrue(sparkle.automaticallyChecksForUpdates)
        XCTAssertTrue(quiet.paused, "an update downloaded before waits for the app to quit instead of relaunching it")

        choice.automatic = true
        XCTAssertTrue(sparkle.automaticallyDownloadsUpdates)
        XCTAssertFalse(quiet.paused)
    }

    func testAnAppLaunchedAgainAsksFirstWhenThatWasTheChoice() {
        let earlier = UpdateChoice(defaults: suite.defaults)
        earlier.automatic = false
        let quiet = QuietInstaller(moment: { nil }, center: NotificationCenter(), every: nil)
        let updates = Updates(info: ["SUPublicEDKey": key, "SUFeedURL": feed], startingUpdater: false, quiet: quiet, defaults: suite.defaults)
        XCTAssertEqual(updates.choice?.automatic, false)
        XCTAssertTrue(quiet.paused)
        let sparkle = SparkleSettings(checks: true, downloads: true)
        updates.choice.map { updates.follow($0, in: sparkle) }
        XCTAssertFalse(sparkle.automaticallyDownloadsUpdates)
        XCTAssertTrue(sparkle.automaticallyChecksForUpdates)
    }

    func testTickingTheBoxInSparklesUpdateWindowIsAChoiceToo() {
        let choice = UpdateChoice(defaults: suite.defaults)
        choice.automatic = false
        var sent: [Bool] = []
        let watching = choice.$automatic.dropFirst().sink { sent.append($0) }
        choice.adopt(from: SparkleSettings(checks: true, downloads: false))
        XCTAssertEqual(sent, [], "Sparkle saying what the app chose changes nothing")
        choice.adopt(from: SparkleSettings(checks: true, downloads: true))
        XCTAssertEqual(sent, [true])
        XCTAssertTrue(UpdateChoice(defaults: suite.defaults).automatic)
        watching.cancel()
    }

    func testADownloadedUpdateWaitsForAQuietMomentInsteadOfAsking() throws {
        let quiet = QuietInstaller(moment: { QuietInstaller.Moment(active: true, idle: 0, onScreen: true) }, center: NotificationCenter(), every: nil)
        let updates = Updates(info: ["SUPublicEDKey": key, "SUFeedURL": feed], startingUpdater: false, quiet: quiet)
        let controller = try XCTUnwrap(updates.controller)
        var installed = 0
        XCTAssertTrue(updates.updater(controller.updater, willInstallUpdateOnQuit: .empty(), immediateInstallationBlock: { installed += 1 }), "the app installs it itself, so Sparkle shows nothing")
        XCTAssertTrue(quiet.isWaiting)
        XCTAssertEqual(installed, 0, "the update installs when the app quits or at a quiet moment, not at once")
    }
}

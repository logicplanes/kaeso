import AppKit
import Sparkle
import XCTest
@testable import Kaeso

@MainActor
final class UpdatesTests: XCTestCase {
    private let feed = "https://github.com/logicplanes/kaeso/releases/latest/download/appcast.xml"
    private let key = Data(repeating: 7, count: 32).base64EncodedString()
    private let app = Bundle(for: AppDelegate.self)

    private func appMenu() throws -> NSMenu {
        let bar = MainMenu.build(app: NSObject(), window: NSObject(), instances: NSMenu(title: "Instance"))
        return try XCTUnwrap(bar.items.first?.submenu)
    }

    func testABuildWithoutTheKeyNeverStartsTheUpdater() {
        XCTAssertEqual(app.object(forInfoDictionaryKey: "SUPublicEDKey") as? String, "")
        XCTAssertNil(UpdateFeed(info: app.infoDictionary ?? [:]))
        XCTAssertNil(Updates().controller)
        XCTAssertNil(Updates(info: [:]).controller)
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
        XCTAssertNotNil(Updates(info: info, startingUpdater: false).controller)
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

    func testTheAppMenuHasNoUpdateItem() throws {
        let menu = try appMenu()
        XCTAssertEqual(menu.items.first?.title, "About Kaeso")
        XCTAssertTrue(menu.items[1].isSeparatorItem)
        XCTAssertEqual(menu.items[2].title, "Settings…")
        XCTAssertFalse(menu.items.contains { $0.title.localizedCaseInsensitiveContains("update") }, "\(menu.items.map(\.title))")
    }

    func testSparkleChecksDownloadsAndInstallsWithoutAsking() {
        XCTAssertEqual(app.object(forInfoDictionaryKey: "SUEnableAutomaticChecks") as? Bool, true, "with the key, Sparkle never asks whether to check")
        XCTAssertEqual(app.object(forInfoDictionaryKey: "SUAutomaticallyUpdate") as? Bool, true)
        XCTAssertNil(app.object(forInfoDictionaryKey: "SUAllowsAutomaticUpdates"), "nothing may forbid downloading in the background")
        XCTAssertNil(app.object(forInfoDictionaryKey: "SUScheduledCheckInterval"), "Sparkle looks once a day, its default")
    }

    func testAnEarlierNoToSparklesQuestionNoLongerTurnsUpdatesOff() throws {
        let defaults = UserDefaults.standard
        let keys = ["SUEnableAutomaticChecks", "SUAutomaticallyUpdate"]
        defer { keys.forEach(defaults.removeObject(forKey:)) }
        for key in keys { defaults.set(false, forKey: key) }
        let controller = try XCTUnwrap(Updates(info: ["SUPublicEDKey": key, "SUFeedURL": feed], startingUpdater: false).controller)
        XCTAssertTrue(controller.updater.automaticallyChecksForUpdates)
        XCTAssertTrue(controller.updater.automaticallyDownloadsUpdates)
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

import AppKit
import Sparkle
import XCTest
@testable import Kaeso

@MainActor
final class UpdatesTests: XCTestCase {
    private let feed = "https://github.com/logicplanes/kaeso/releases/latest/download/appcast.xml"
    private let key = Data(repeating: 7, count: 32).base64EncodedString()
    private let app = Bundle(for: AppDelegate.self)

    private func appMenu(updater: AnyObject?) throws -> NSMenu {
        let bar = MainMenu.build(app: NSObject(), window: NSObject(), instances: NSMenu(title: "Instance"), updater: updater)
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

    func testWithoutTheUpdaterTheAppMenuHasNoUpdateItem() throws {
        let menu = try appMenu(updater: nil)
        XCTAssertEqual(menu.items.first?.title, "About Kaeso")
        XCTAssertTrue(menu.items[1].isSeparatorItem)
        XCTAssertFalse(menu.items.contains { $0.action == #selector(SPUStandardUpdaterController.checkForUpdates(_:)) })
    }

    func testCheckForUpdatesSitsBelowAboutAndAsksSparkle() throws {
        let controller = try XCTUnwrap(Updates(info: ["SUPublicEDKey": key, "SUFeedURL": feed], startingUpdater: false).controller)
        let menu = try appMenu(updater: controller)
        XCTAssertEqual(menu.items.prefix(2).map(\.title), ["About Kaeso", "Check for Updates…"])
        XCTAssertTrue(menu.items[2].isSeparatorItem)
        let item = menu.items[1]
        XCTAssertTrue(item.target === controller)
        XCTAssertEqual(item.action, #selector(SPUStandardUpdaterController.checkForUpdates(_:)))
        XCTAssertEqual(item.keyEquivalent, "")
    }

    func testCheckForUpdatesIsOffUntilSparkleCanCheck() throws {
        let controller = try XCTUnwrap(Updates(info: ["SUPublicEDKey": key, "SUFeedURL": feed], startingUpdater: false).controller)
        let item = try appMenu(updater: controller).items[1]
        let validation = try XCTUnwrap(controller as? NSMenuItemValidation)
        XCTAssertFalse(controller.updater.canCheckForUpdates)
        XCTAssertFalse(validation.validateMenuItem(item))
    }
}

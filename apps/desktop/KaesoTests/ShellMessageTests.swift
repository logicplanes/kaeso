import XCTest
@testable import Kaeso

final class ShellMessageTests: XCTestCase {
    private func message(_ body: [String: Any]) -> ShellMessage? {
        ShellMessage(body as NSDictionary)
    }

    func testBodiesThatAreNotMessages() {
        XCTAssertNil(ShellMessage("drag"))
        XCTAssertNil(ShellMessage(42))
        XCTAssertNil(ShellMessage(["drag"]))
        XCTAssertNil(ShellMessage(NSNull()))
        XCTAssertNil(message([:]))
        XCTAssertNil(message(["kind": "drag"]))
        XCTAssertNil(message(["type": 1]))
    }

    func testUnknownTypes() {
        XCTAssertNil(message(["type": "bogus"]))
        XCTAssertNil(message(["type": "Drag"]))
        XCTAssertNil(message(["type": ""]))
    }

    func testDragAndSwitch() {
        XCTAssertEqual(message(["type": "drag"]), .drag)
        XCTAssertEqual(message(["type": "drag", "extra": true]), .drag)
        XCTAssertEqual(message(["type": "switch-instance"]), .switchInstance)
        XCTAssertEqual(message(["type": "browser-sign-in"]), .browserSignIn(recent: false))
        XCTAssertEqual(message(["type": "browser-sign-in", "recent": true]), .browserSignIn(recent: true))
    }

    func testThemeTakesLightOrDarkOnly() {
        XCTAssertEqual(message(["type": "theme", "value": "light"]), .theme("light"))
        XCTAssertEqual(message(["type": "theme", "value": "dark"]), .theme("dark"))
        XCTAssertEqual(message(["type": "theme", "value": "system"]), .theme(nil))
        XCTAssertEqual(message(["type": "theme", "value": "Dark"]), .theme(nil))
        XCTAssertEqual(message(["type": "theme", "value": NSNull()]), .theme(nil))
        XCTAssertEqual(message(["type": "theme", "value": 1]), .theme(nil))
        XCTAssertEqual(message(["type": "theme"]), .theme(nil))
    }

    func testFrameReadsWhatThePageReports() {
        let body: [String: Any] = ["type": "frame", "present": true, "collapsed": false, "width": NSNumber(value: 248.5), "panel": "rgb(255, 255, 255)"]
        XCTAssertEqual(message(body), .frame(ShellFrame(present: true, collapsed: false, sidebarWidth: 248.5, panel: "rgb(255, 255, 255)")))
        XCTAssertEqual(
            message(["type": "frame", "present": NSNumber(value: true), "collapsed": NSNumber(value: true), "width": NSNumber(value: 0)]),
            .frame(ShellFrame(present: true, collapsed: true, sidebarWidth: 0, panel: nil))
        )
    }

    func testFrameFillsInWhatIsMissing() {
        XCTAssertEqual(message(["type": "frame"]), .frame(ShellFrame()))
        XCTAssertEqual(message(["type": "frame", "present": "yes", "width": "240", "panel": 3]), .frame(ShellFrame()))
    }

    func testFrameTakesWhereTheSidebarsFirstRowStartsAndEnds() {
        let body: [String: Any] = ["type": "frame", "present": true, "width": NSNumber(value: 248), "content": [NSNumber(value: 27), NSNumber(value: 224)]]
        XCTAssertEqual(message(body), .frame(ShellFrame(present: true, sidebarWidth: 248, contentLeft: 27, contentRight: 224)))
        let refused: [Any] = [
            [NSNumber(value: 224), NSNumber(value: 27)],
            [NSNumber(value: 27)],
            [NSNumber(value: 27), NSNumber(value: 224), NSNumber(value: 240)],
            [NSNumber(value: -4), NSNumber(value: 224)],
            [NSNumber(value: 27), NSNumber(value: Double.infinity)],
            [NSNumber(value: Double.nan), NSNumber(value: 224)],
            ["27", "224"],
            "27 224",
        ]
        for content in refused {
            XCTAssertEqual(message(["type": "frame", "present": true, "content": content]), .frame(ShellFrame(present: true)), "\(content)")
        }
    }

    func testFrameWidthIsNeverNegativeOrNotANumber() {
        for width in [Double.nan, -Double.nan, -12, -Double.infinity, Double.infinity] {
            XCTAssertEqual(message(["type": "frame", "present": true, "width": NSNumber(value: width)]), .frame(ShellFrame(present: true, sidebarWidth: 0)), "\(width)")
        }
        XCTAssertEqual(message(["type": "frame", "width": NSNumber(value: 320)]), .frame(ShellFrame(sidebarWidth: 320)))
    }

    func testAppearanceTakesASidebarAndATransparency() {
        XCTAssertEqual(message(["type": "appearance", "sidebar": "glass"]), .appearance(sidebar: "glass", transparency: nil))
        XCTAssertEqual(message(["type": "appearance", "transparency": NSNumber(value: 0.3)]), .appearance(sidebar: nil, transparency: 0.3))
        XCTAssertEqual(
            message(["type": "appearance", "sidebar": "solid", "transparency": NSNumber(value: 0.75)]),
            .appearance(sidebar: "solid", transparency: 0.75)
        )
    }

    func testAppearanceTransparencyStaysBetweenZeroAndOne() {
        XCTAssertEqual(message(["type": "appearance", "transparency": NSNumber(value: 1.7)]), .appearance(sidebar: nil, transparency: 1))
        XCTAssertEqual(message(["type": "appearance", "transparency": NSNumber(value: -0.2)]), .appearance(sidebar: nil, transparency: 0))
        XCTAssertEqual(message(["type": "appearance", "transparency": NSNumber(value: 1)]), .appearance(sidebar: nil, transparency: 1))
        XCTAssertEqual(message(["type": "appearance", "sidebar": "glass", "transparency": NSNumber(value: Double.nan)]), .appearance(sidebar: "glass", transparency: nil))
        XCTAssertEqual(message(["type": "appearance", "sidebar": "glass", "transparency": NSNumber(value: Double.infinity)]), .appearance(sidebar: "glass", transparency: nil))
    }

    func testAppearanceWithNothingToChangeIsNoMessage() {
        XCTAssertNil(message(["type": "appearance"]))
        XCTAssertNil(message(["type": "appearance", "transparency": NSNumber(value: Double.nan)]))
        XCTAssertNil(message(["type": "appearance", "sidebar": 3, "transparency": "0.5"]))
    }

    func testUpdatesTakeAChoiceThatIsABoolean() {
        XCTAssertEqual(message(["type": "updates", "automatic": true]), .updates(automatic: true))
        XCTAssertEqual(message(["type": "updates", "automatic": false]), .updates(automatic: false))
        XCTAssertEqual(message(["type": "updates", "automatic": kCFBooleanFalse as Any]), .updates(automatic: false))
    }

    func testUpdatesWithoutAChoiceIsNoMessage() {
        XCTAssertNil(message(["type": "updates"]))
        XCTAssertNil(message(["type": "updates", "automatic": NSNumber(value: 1)]))
        XCTAssertNil(message(["type": "updates", "automatic": NSNumber(value: 0)]))
        XCTAssertNil(message(["type": "updates", "automatic": "false"]))
        XCTAssertNil(message(["type": "updates", "automatic": NSNull()]))
        XCTAssertNil(message(["type": "updates", "mode": "manual"]))
    }

    func testCheckForUpdatesNeedsNothingElse() {
        XCTAssertEqual(message(["type": "check-for-updates"]), .checkForUpdates)
        XCTAssertEqual(message(["type": "check-for-updates", "automatic": true]), .checkForUpdates)
        XCTAssertNil(message(["type": "check_for_updates"]))
        XCTAssertNil(message(["type": "checkForUpdates"]))
    }

    func testOnlyTheInstanceMaySteerTheApp() {
        XCTAssertFalse(ShellMessage.drag.needsInstanceOrigin)
        XCTAssertFalse(ShellMessage.theme("dark").needsInstanceOrigin)
        XCTAssertFalse(ShellMessage.theme(nil).needsInstanceOrigin)
        XCTAssertTrue(ShellMessage.frame(ShellFrame()).needsInstanceOrigin)
        XCTAssertTrue(ShellMessage.switchInstance.needsInstanceOrigin)
        XCTAssertTrue(ShellMessage.appearance(sidebar: "glass", transparency: nil).needsInstanceOrigin)
        XCTAssertTrue(ShellMessage.updates(automatic: false).needsInstanceOrigin)
        XCTAssertTrue(ShellMessage.updates(automatic: true).needsInstanceOrigin)
        XCTAssertTrue(ShellMessage.checkForUpdates.needsInstanceOrigin)
        XCTAssertTrue(ShellMessage.browserSignIn(recent: false).needsInstanceOrigin)
        XCTAssertTrue(ShellMessage.browserSignIn(recent: true).needsInstanceOrigin)
    }
}

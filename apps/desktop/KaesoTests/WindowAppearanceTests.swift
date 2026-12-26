import XCTest
@testable import Kaeso

@MainActor
final class WindowReduceTransparencyTests: XCTestCase {
    private let suite = DefaultsSuite()

    override func tearDown() {
        suite.remove()
        super.tearDown()
    }

    func testTheConsoleIsOfferedSolidAloneWhileReduceTransparencyIsOn() {
        let settings = AppearanceSettings(defaults: suite.defaults, reduceTransparency: { true })
        settings.sidebar = .translucent
        XCTAssertEqual(settings.effective, .solid)
        XCTAssertEqual(settings.shellState.sidebar, "solid")
        XCTAssertEqual(settings.shellState.styles, ["solid"])
    }

    func testTheChoiceIsKeptForWhenReduceTransparencyIsOff() {
        var reduce = true
        let settings = AppearanceSettings(defaults: suite.defaults, reduceTransparency: { reduce })
        settings.sidebar = .translucent
        reduce = false
        settings.systemSettingsChanged()
        XCTAssertFalse(settings.reducesTransparency)
        XCTAssertEqual(settings.effective, .translucent)
        XCTAssertEqual(settings.shellState.styles, ["translucent", "solid"])
        XCTAssertEqual(AppearanceSettings(defaults: suite.defaults, reduceTransparency: { false }).sidebar, .translucent)
    }
}

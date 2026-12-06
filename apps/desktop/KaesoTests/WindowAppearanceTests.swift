import XCTest
@testable import Kaeso

final class WindowAppearanceTests: XCTestCase {
    func testReduceTransparencyDrawsEveryLookSolid() {
        for style in SidebarStyle.allCases {
            XCTAssertEqual(SidebarStyle.effective(style, glassAvailable: true, reduceTransparency: true), .solid, style.rawValue)
        }
    }

    func testGlassFallsBackToTranslucentBeforeMacOS26() {
        XCTAssertEqual(SidebarStyle.effective(.glass, glassAvailable: false, reduceTransparency: false), .translucent)
        XCTAssertEqual(SidebarStyle.effective(.glass, glassAvailable: true, reduceTransparency: false), .glass)
        XCTAssertEqual(SidebarStyle.effective(.solid, glassAvailable: false, reduceTransparency: false), .solid)
    }
}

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
        XCTAssertEqual(settings.shellState.styles, SidebarStyle.available.map(\.rawValue))
        XCTAssertEqual(AppearanceSettings(defaults: suite.defaults, reduceTransparency: { false }).sidebar, .translucent)
    }
}

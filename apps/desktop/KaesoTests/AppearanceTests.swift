import AppKit
import XCTest
@testable import Kaeso

final class CSSColorTests: XCTestCase {
    private func components(_ text: String?) -> [Double]? {
        guard let color = CSSColor.parse(text)?.usingColorSpace(.sRGB) else { return nil }
        return [color.redComponent, color.greenComponent, color.blueComponent, color.alphaComponent].map { Double($0) }
    }

    private func assertColor(_ text: String, _ expected: [Double], file: StaticString = #filePath, line: UInt = #line) {
        guard let actual = components(text) else { return XCTFail("\(text) didn't parse", file: file, line: line) }
        for (a, e) in zip(actual, expected) { XCTAssertEqual(a, e, accuracy: 0.002, text, file: file, line: line) }
    }

    func testRGB() {
        assertColor("rgb(255, 0, 0)", [1, 0, 0, 1])
        assertColor("rgb(0, 128, 255)", [0, 128.0 / 255, 1, 1])
        assertColor("rgb(10,20,30)", [10.0 / 255, 20.0 / 255, 30.0 / 255, 1])
    }

    func testRGBA() {
        assertColor("rgba(0, 0, 0, 0.5)", [0, 0, 0, 0.5])
        assertColor("rgba(255, 255, 255, 0.9)", [1, 1, 1, 0.9])
        assertColor("rgba(18, 18, 18, 1)", [18.0 / 255, 18.0 / 255, 18.0 / 255, 1])
    }

    func testSpaceSyntaxWithASlash() {
        assertColor("rgb(10 20 30)", [10.0 / 255, 20.0 / 255, 30.0 / 255, 1])
        assertColor("rgb(10 20 30 / 0.25)", [10.0 / 255, 20.0 / 255, 30.0 / 255, 0.25])
        assertColor("rgba(255 255 255 / 0.5)", [1, 1, 1, 0.5])
    }

    func testTransparentIsNoColor() {
        XCTAssertNil(CSSColor.parse("transparent"))
        XCTAssertNil(CSSColor.parse("rgba(0, 0, 0, 0)"))
        XCTAssertNil(CSSColor.parse("rgb(0 0 0 / 0)"))
    }

    func testGarbageIsNoColor() {
        for text in [nil, "", "rgb", "rgb()", "rgb(1, 2)", "rgb(a, b, c)", "rgb(1, 2, 3", "hsl(0, 0%, 0%)", "#ffffff", "red", "color(srgb 1 0 0)", "oklch(0.5 0.1 200)", " rgb(1, 2, 3)"] {
            XCTAssertNil(CSSColor.parse(text), text ?? "nil")
        }
    }
}

final class TranslucencyTests: XCTestCase {
    func testTheMiddleShowsTheMaterialAsItIs() {
        XCTAssertEqual(Translucency.veil(0.5), 0)
        XCTAssertEqual(Translucency.groundTint(0.5), 0.6, accuracy: 1e-9)
        XCTAssertEqual(Translucency.materialAlpha(0.5), 1)
    }

    func testLessTransparencyLaysAVeilOverTheMaterial() {
        XCTAssertEqual(Translucency.veil(0), 0.85, accuracy: 1e-9)
        XCTAssertEqual(Translucency.veil(0.25), 0.425, accuracy: 1e-9)
        XCTAssertEqual(Translucency.materialAlpha(0), 1)
        XCTAssertEqual(Translucency.materialAlpha(0.25), 1)
    }

    func testMoreTransparencyThinsTheMaterial() {
        XCTAssertEqual(Translucency.veil(0.75), 0)
        XCTAssertEqual(Translucency.veil(1), 0)
        XCTAssertEqual(Translucency.materialAlpha(0.75), 0.85, accuracy: 1e-9)
        XCTAssertEqual(Translucency.materialAlpha(1), 0.7, accuracy: 1e-9)
    }

    func testBothChangeSteadilyAcrossTheSlider() {
        let steps = stride(from: 0.0, through: 1.0, by: 0.05).map { $0 }
        for (a, b) in zip(steps, steps.dropFirst()) {
            XCTAssertGreaterThanOrEqual(Translucency.veil(a), Translucency.veil(b))
            XCTAssertGreaterThanOrEqual(Translucency.materialAlpha(a), Translucency.materialAlpha(b))
            XCTAssertTrue((0...1).contains(Translucency.veil(a)))
            XCTAssertTrue((0...1).contains(Translucency.materialAlpha(b)))
        }
    }
}

@MainActor
final class AppearanceSettingsTests: XCTestCase {
    nonisolated private let suite = DefaultsSuite()

    nonisolated override func tearDown() {
        suite.remove()
        super.tearDown()
    }

    private func makeSettings(reduceTransparency: @escaping () -> Bool = { false }) -> AppearanceSettings {
        AppearanceSettings(defaults: suite.defaults, reduceTransparency: reduceTransparency)
    }

    func testDefaults() {
        let settings = makeSettings()
        XCTAssertEqual(settings.sidebar, .translucent)
        XCTAssertEqual(settings.transparency, AppearanceSettings.defaultTransparency)
        XCTAssertEqual(AppearanceSettings.defaultTransparency, 0.5)
    }

    func testSavedValuesComeBack() {
        let first = makeSettings()
        first.sidebar = .solid
        first.transparency = 0.3
        let second = makeSettings()
        XCTAssertEqual(second.sidebar, .solid)
        XCTAssertEqual(second.transparency, 0.3)
    }

    func testSavedTransparencyStaysBetweenZeroAndOne() {
        suite.defaults.set(3.5, forKey: "appearance.transparency")
        XCTAssertEqual(makeSettings().transparency, 1)
        suite.defaults.set(-1, forKey: "appearance.transparency")
        XCTAssertEqual(makeSettings().transparency, 0)
        suite.defaults.set(0, forKey: "appearance.transparency")
        XCTAssertEqual(makeSettings().transparency, 0)
    }

    func testAnUnknownSavedStyleFallsBackToTranslucent() {
        suite.defaults.set("frosted", forKey: "appearance.sidebar")
        XCTAssertEqual(makeSettings().sidebar, .translucent)
    }

    func testSavedGlassNeedsTheSystemToHaveIt() {
        suite.defaults.set("glass", forKey: "appearance.sidebar")
        XCTAssertEqual(makeSettings().sidebar, SidebarStyle.glassAvailable ? .glass : .translucent)
    }

    func testAvailableStylesFollowTheSystem() {
        XCTAssertEqual(SidebarStyle.available, SidebarStyle.glassAvailable ? [.translucent, .glass, .solid] : [.translucent, .solid])
        if #available(macOS 26.0, *) { XCTAssertTrue(SidebarStyle.glassAvailable) } else { XCTAssertFalse(SidebarStyle.glassAvailable) }
    }

    func testChooseTakesOnlyAvailableStyles() {
        let settings = makeSettings()
        settings.choose("solid")
        XCTAssertEqual(settings.sidebar, .solid)
        XCTAssertEqual(suite.defaults.string(forKey: "appearance.sidebar"), "solid")
        settings.choose("bogus")
        settings.choose("")
        settings.choose("Solid")
        XCTAssertEqual(settings.sidebar, .solid)
        settings.choose("glass")
        XCTAssertEqual(settings.sidebar, SidebarStyle.glassAvailable ? .glass : .solid)
    }

    func testShellStateTellsThePageWhatItCanChoose() {
        let settings = makeSettings()
        settings.transparency = 0.7
        XCTAssertEqual(settings.shellState, ShellAppearance(sidebar: "translucent", transparency: 0.7, styles: SidebarStyle.available.map(\.rawValue)))
    }

    func testReduceTransparencyDrawsEveryStyleSolid() {
        for style in SidebarStyle.allCases {
            XCTAssertEqual(SidebarStyle.effective(style, glassAvailable: true, reduceTransparency: true), .solid)
            XCTAssertEqual(SidebarStyle.effective(style, glassAvailable: false, reduceTransparency: true), .solid)
        }
        XCTAssertEqual(SidebarStyle.effective(.glass, glassAvailable: true, reduceTransparency: false), .glass)
        XCTAssertEqual(SidebarStyle.effective(.glass, glassAvailable: false, reduceTransparency: false), .translucent)
        XCTAssertEqual(SidebarStyle.effective(.translucent, glassAvailable: false, reduceTransparency: false), .translucent)
    }

    func testReduceTransparencyOffersThePageSolidAloneAndKeepsTheChoice() {
        suite.defaults.set("translucent", forKey: "appearance.sidebar")
        let settings = makeSettings(reduceTransparency: { true })
        XCTAssertTrue(settings.reducesTransparency)
        XCTAssertEqual(settings.sidebar, .translucent)
        XCTAssertEqual(settings.effective, .solid)
        XCTAssertEqual(settings.shellState, ShellAppearance(sidebar: "solid", transparency: 0.5, styles: ["solid"]))
        XCTAssertEqual(suite.defaults.string(forKey: "appearance.sidebar"), "translucent")
    }

    func testTurningReduceTransparencyOnAndOffFollowsTheSystem() {
        var reduce = false
        let settings = makeSettings(reduceTransparency: { reduce })
        XCTAssertEqual(settings.effective, .translucent)
        reduce = true
        settings.systemSettingsChanged()
        XCTAssertTrue(settings.reducesTransparency)
        XCTAssertEqual(settings.effective, .solid)
        reduce = false
        settings.systemSettingsChanged()
        XCTAssertFalse(settings.reducesTransparency)
        XCTAssertEqual(settings.shellState.sidebar, "translucent")
    }

    func testStylesHaveTitles() {
        XCTAssertEqual(SidebarStyle.translucent.title, "Translucent")
        XCTAssertEqual(SidebarStyle.glass.title, "Liquid Glass")
        XCTAssertEqual(SidebarStyle.solid.title, "Solid")
        XCTAssertEqual(SidebarStyle.allCases.map(\.id), ["translucent", "glass", "solid"])
    }
}
